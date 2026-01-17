use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post, put},
    Json, Router,
};
use tower_http::cors::{Any, CorsLayer};
use chrono::{NaiveDate, Utc};
use redis::{AsyncCommands, Client};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Homework {
    pub id: Option<u64>,
    pub title: String,
    pub description: String,
    pub due_date: NaiveDate,
    pub state: HomeworkState,
    pub completed_date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum HomeworkState {
    Pending,
    Done,
}

#[derive(Clone)]
pub struct AppState {
    redis_client: Arc<Client>,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    error: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateHomeworkRequest {
    title: String,
    description: String,
    due_date: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub struct ListHomeworkQuery {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

#[tokio::main]
async fn main() {
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());

    let redis_client = Client::open(redis_url).expect("Failed to create Redis client");

    let state = AppState {
        redis_client: Arc::new(redis_client),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/homework", get(list_homework))
        .route("/homework", post(create_homework))
        .route("/homework/{id}", get(get_homework))
        .route("/homework/{id}/complete", put(complete_homework))
        .route("/homework/{id}/uncomplete", put(uncomplete_homework))
        .route("/homework/{id}", delete(delete_homework))
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    println!("Server running on http://0.0.0.0:3000");

    axum::serve(listener, app)
        .await
        .expect("Server failed");
}

async fn list_homework(
    State(state): State<AppState>,
    Query(query): Query<ListHomeworkQuery>,
) -> Result<Json<Vec<Homework>>, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let min_score = query
        .from
        .map(|d| d.format("%Y%m%d").to_string())
        .unwrap_or_else(|| "-inf".to_string());
    let max_score = query
        .to
        .map(|d| d.format("%Y%m%d").to_string())
        .unwrap_or_else(|| "+inf".to_string());

    let homework_ids: Vec<(String, f64)> = con
        .zrangebyscore_withscores("homework:by_due_date", &min_score, &max_score)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to fetch homework IDs: {}", e),
                }),
            )
        })?;

    let mut homework_list = Vec::new();

    for (id_str, _) in homework_ids {
        let id: u64 = id_str.parse().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Invalid homework ID in database".to_string(),
                }),
            )
        })?;

        if let Ok(Some(homework)) = get_homework_by_id(&mut con, id).await {
            homework_list.push(homework);
        }
    }

    Ok(Json(homework_list))
}

async fn get_homework(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Homework>, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let homework = get_homework_by_id(&mut con, id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to fetch homework: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    error: "Homework not found".to_string(),
                }),
            )
        })?;

    Ok(Json(homework))
}

async fn create_homework(
    State(state): State<AppState>,
    Json(payload): Json<CreateHomeworkRequest>,
) -> Result<Json<Homework>, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let id: u64 = con.incr("homework:next_id", 1).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to generate ID: {}", e),
            }),
        )
    })?;

    let homework = Homework {
        id: Some(id),
        title: payload.title,
        description: payload.description,
        due_date: payload.due_date,
        state: HomeworkState::Pending,
        completed_date: None,
    };

    let key = format!("homework:{}", id);

    let due_date_str = homework.due_date.format("%Y-%m-%d").to_string();

    con.hset_multiple::<_, _, _, ()>(
        &key,
        &[
            ("title", homework.title.as_str()),
            ("description", homework.description.as_str()),
            ("due_date", &due_date_str),
            ("state", "pending"),
            ("completed_date", ""),
        ],
    )
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to save homework: {}", e),
            }),
        )
    })?;

    let due_score = homework.due_date.format("%Y%m%d").to_string().parse::<f64>().unwrap();
    con.zadd::<_, _, _, ()>("homework:by_due_date", id.to_string(), due_score)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to index homework: {}", e),
                }),
            )
        })?;

    Ok(Json(homework))
}

async fn complete_homework(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Homework>, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let key = format!("homework:{}", id);

    let exists: bool = con.exists(&key).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to check homework existence: {}", e),
            }),
        )
    })?;

    if !exists {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Homework not found".to_string(),
            }),
        ));
    }

    let completed_date = Utc::now().date_naive();
    let completed_date_str = completed_date.format("%Y-%m-%d").to_string();

    con.hset_multiple::<_, _, _, ()>(
        &key,
        &[
            ("state", "done"),
            ("completed_date", &completed_date_str),
        ],
    )
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to update homework: {}", e),
            }),
        )
    })?;

    let homework = get_homework_by_id(&mut con, id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to fetch updated homework: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Homework vanished after update".to_string(),
                }),
            )
        })?;

    Ok(Json(homework))
}

async fn uncomplete_homework(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Homework>, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let key = format!("homework:{}", id);

    let exists: bool = con.exists(&key).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to check homework existence: {}", e),
            }),
        )
    })?;

    if !exists {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Homework not found".to_string(),
            }),
        ));
    }

    con.hset_multiple::<_, _, _, ()>(
        &key,
        &[
            ("state", "pending"),
            ("completed_date", ""),
        ],
    )
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to update homework: {}", e),
            }),
        )
    })?;

    let homework = get_homework_by_id(&mut con, id)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to fetch updated homework: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Homework vanished after update".to_string(),
                }),
            )
        })?;

    Ok(Json(homework))
}

async fn delete_homework(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let mut con = state
        .redis_client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Redis connection error: {}", e),
                }),
            )
        })?;

    let key = format!("homework:{}", id);

    let deleted: i32 = con.del(&key).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to delete homework: {}", e),
            }),
        )
    })?;

    if deleted == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Homework not found".to_string(),
            }),
        ));
    }

    con.zrem::<_, _, ()>("homework:by_due_date", id.to_string())
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to remove from index: {}", e),
                }),
            )
        })?;

    Ok(StatusCode::NO_CONTENT)
}

async fn get_homework_by_id(
    con: &mut redis::aio::MultiplexedConnection,
    id: u64,
) -> Result<Option<Homework>, redis::RedisError> {
    let key = format!("homework:{}", id);

    let exists: bool = con.exists(&key).await?;
    if !exists {
        return Ok(None);
    }

    let fields: Vec<String> = con
        .hgetall(&key)
        .await?;

    if fields.is_empty() {
        return Ok(None);
    }

    let mut title = String::new();
    let mut description = String::new();
    let mut due_date_str = String::new();
    let mut state_str = String::new();
    let mut completed_date_str = String::new();

    for i in (0..fields.len()).step_by(2) {
        let field = &fields[i];
        let value = &fields[i + 1];

        match field.as_str() {
            "title" => title = value.clone(),
            "description" => description = value.clone(),
            "due_date" => due_date_str = value.clone(),
            "state" => state_str = value.clone(),
            "completed_date" => completed_date_str = value.clone(),
            _ => {}
        }
    }

    let due_date = NaiveDate::parse_from_str(&due_date_str, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());

    let state = match state_str.as_str() {
        "done" => HomeworkState::Done,
        _ => HomeworkState::Pending,
    };

    let completed_date = if !completed_date_str.is_empty() {
        NaiveDate::parse_from_str(&completed_date_str, "%Y-%m-%d").ok()
    } else {
        None
    };

    Ok(Some(Homework {
        id: Some(id),
        title,
        description,
        due_date,
        state,
        completed_date,
    }))
}
