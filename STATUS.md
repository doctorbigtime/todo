# Project Status

## Completed

### Backend Implementation
- ✅ Rust HTTP server using Axum framework
- ✅ Redis integration with async client
- ✅ JSON API with proper error handling
- ✅ CORS support for cross-origin requests

### Data Model
- ✅ Redis hash storage for homework items (`homework:{id}`)
- ✅ Sorted set index for due date queries (`homework:by_due_date`)
- ✅ Auto-incrementing ID counter (`homework:next_id`)
- ✅ Simple date format (YYYY-MM-DD) with YYYYMMDD scores

### API Endpoints
- ✅ `GET /homework` - List all homework sorted by due date
- ✅ `GET /homework?from=&to=` - Filter by date range
- ✅ `GET /homework/:id` - Get specific homework
- ✅ `POST /homework` - Create new homework
- ✅ `PUT /homework/:id/complete` - Mark as done
- ✅ `PUT /homework/:id/uncomplete` - Mark as pending
- ✅ `DELETE /homework/:id` - Delete homework

### Data Fields
- ✅ `id` - Auto-incrementing unique identifier
- ✅ `title` - Homework title
- ✅ `description` - Details about the homework
- ✅ `due_date` - Date in YYYY-MM-DD format
- ✅ `state` - Either "pending" or "done"
- ✅ `completed_date` - Date when marked complete (null if pending)

### Web UI
- ✅ Single-page HTML/CSS/JS frontend (`static/index.html`)
- ✅ Gruvbox dark theme
- ✅ List homework with completion checkboxes
- ✅ Add homework form (fixed at bottom)
- ✅ Delete button for each item
- ✅ Connects to API via fetch (CORS enabled)

## Pending

### Features to Add
- ⏳ Filter by state (pending/done)
- ⏳ Pagination for large lists
- ⏳ Authentication/authorization

### Testing
- ⏳ Add unit tests
- ⏳ Add integration tests

## Technical Stack

- **Language**: Rust (2024 edition)
- **HTTP Framework**: Axum 0.8
- **Database**: Redis 0.27 (with tokio async)
- **Runtime**: Tokio (full features)
- **Serialization**: Serde + serde_json
- **Date/Time**: Chrono 0.4 (NaiveDate)
- **Middleware**: tower-http (CORS)

## Server Configuration

- **Default Port**: 3000
- **Default Redis URL**: redis://127.0.0.1:6379
- **Redis URL Override**: Set `REDIS_URL` environment variable

## Running

1. Start Redis: `redis-server`
2. Start API server: `cargo run`
3. Serve UI: `cd static && python -m http.server 8080`
4. Open `http://localhost:8080/index.html`
