# Homework Tracker API

A simple HTTP backend for managing kid's homework with Redis storage.

## Redis Data Model

The application uses the following Redis data structures:

- `homework:{id}` - Hash containing homework fields (title, description, due_date, state, completed_date)
- `homework:by_due_date` - Sorted set for querying homework by due date (score is YYYYMMDD integer, e.g., 20260115)
- `homework:next_id` - Counter for auto-incrementing homework IDs

### Date Format

All dates use simple `YYYY-MM-DD` format (e.g., `2026-01-15`). No timestamps.

## Setup

1. Install and start Redis locally:
```bash
redis-server
```

2. Build and run the server:
```bash
cargo run
```

The server will start on `http://0.0.0.0:3000`

You can customize the Redis URL by setting the `REDIS_URL` environment variable:
```bash
REDIS_URL=redis://localhost:6379 cargo run
```

## API Endpoints

### List all homework
```bash
GET /homework
GET /homework?from=2026-01-15
GET /homework?to=2026-01-20
GET /homework?from=2026-01-15&to=2026-01-20
```

Returns homework sorted by due date. Optional `from` and `to` query parameters filter by date range.

Example:
```bash
curl http://localhost:3000/homework
curl "http://localhost:3000/homework?from=2026-01-15&to=2026-01-20"
```

### Get specific homework
```bash
GET /homework/:id
```

Example:
```bash
curl http://localhost:3000/homework/1
```

### Create new homework
```bash
POST /homework
Content-Type: application/json

{
  "title": "Math exercises",
  "description": "Complete pages 42-45",
  "due_date": "2026-01-15"
}
```

Example:
```bash
curl -X POST http://localhost:3000/homework \
  -H "Content-Type: application/json" \
  -d '{
    "title": "Math exercises",
    "description": "Complete pages 42-45",
    "due_date": "2026-01-15"
  }'
```

### Mark homework as complete
```bash
PUT /homework/:id/complete
```

Example:
```bash
curl -X PUT http://localhost:3000/homework/1/complete
```

### Mark homework as incomplete
```bash
PUT /homework/:id/uncomplete
```

Example:
```bash
curl -X PUT http://localhost:3000/homework/1/uncomplete
```

### Delete homework
```bash
DELETE /homework/:id
```

Example:
```bash
curl -X DELETE http://localhost:3000/homework/1
```

## Response Format

### Homework Object
```json
{
  "id": 1,
  "title": "Math exercises",
  "description": "Complete pages 42-45",
  "due_date": "2026-01-15",
  "state": "pending",
  "completed_date": null
}
```

When marked as complete:
```json
{
  "id": 1,
  "title": "Math exercises",
  "description": "Complete pages 42-45",
  "due_date": "2026-01-15",
  "state": "done",
  "completed_date": "2026-01-11"
}
```

### Error Response
```json
{
  "error": "Homework not found"
}
```

## Web UI

A simple web frontend is included in `static/index.html`. It can be served from any web server:

```bash
cd static && python -m http.server 8080
```

Then visit `http://localhost:8080/index.html`. The UI connects to the API at `http://localhost:3000` (configurable via `API_URL` in the script).

Features:
- List homework sorted by due date
- Add new homework via form
- Toggle completion with checkboxes
- Delete homework with x button

CORS is enabled on the API server, so the UI can be served from a different origin.

## Future Enhancements

- Add filtering by state (pending/done)
- Add pagination for large homework lists
- Add authentication
