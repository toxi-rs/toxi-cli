## Docker

```dockerfile
FROM rust:1.85-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/PROJECT_NAME /app/server
EXPOSE 8080
CMD ["/app/server"]
```

```bash
docker build -t PROJECT_NAME:latest .
docker run -p 8080:8080 -e SERVER_HOST=0.0.0.0 PROJECT_NAME:latest
```

## AWS ECS / App Runner

1. Push the Docker image to Amazon ECR.
2. For **App Runner**: connect your ECR repo, set port 8080, configure environment variables in the console.
3. For **ECS/Fargate**: create a task definition with 256 MB memory, deploy as a service behind ALB.

## Google Cloud Run

```bash
gcloud builds submit --tag gcr.io/PROJECT_ID/PROJECT_NAME
gcloud run deploy PROJECT_NAME --image gcr.io/PROJECT_ID/PROJECT_NAME --port 8080
```

## Fly.io

```bash
fly launch --name PROJECT_NAME
fly deploy
```

## Kubernetes

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: PROJECT_NAME
spec:
  replicas: 2
  selector:
    matchLabels:
      app: PROJECT_NAME
  template:
    metadata:
      labels:
        app: PROJECT_NAME
    spec:
      containers:
      - name: server
        image: PROJECT_NAME:latest
        ports:
        - containerPort: 8080
        env:
        - name: SERVER_HOST
          value: "0.0.0.0"
        - name: TOXI_ENV
          value: "production"
---
apiVersion: v1
kind: Service
metadata:
  name: PROJECT_NAME
spec:
  selector:
    app: PROJECT_NAME
  ports:
  - port: 8080
```

## Railway

```bash
railway login
railway init
# Set SERVER_HOST=0.0.0.0 and SERVER_PORT=8080 in Railway dashboard
railway up
```

## Manual VPS

```bash
cargo build --release
scp target/release/PROJECT_NAME user@host:/opt/PROJECT_NAME/server

# systemd service
cat > /etc/systemd/system/PROJECT_NAME.service << 'UNIT'
[Unit]
Description=PROJECT_NAME API server
After=network.target

[Service]
Type=simple
WorkingDirectory=/opt/PROJECT_NAME
ExecStart=/opt/PROJECT_NAME/server
Environment=SERVER_HOST=0.0.0.0
Environment=SERVER_PORT=8080
Restart=always

[Install]
WantedBy=multi-user.target
UNIT
systemctl enable PROJECT_NAME --now
```
