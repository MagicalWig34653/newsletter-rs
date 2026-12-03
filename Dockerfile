# syntax=docker/dockerfile:1

# 1) Oberfläche bauen (plattformunabhängig, daher auf der Build-Plattform)
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS frontend
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

# 2) Programm bauen (nativ für die Zielplattform; in der CI auf passenden Runnern)
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY migrations ./migrations
COPY --from=frontend /src/frontend/dist ./frontend/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked && cp target/release/newsletter /newsletter

# 3) Schlankes Laufzeit-Abbild ohne Root
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /newsletter /usr/local/bin/newsletter
ENV NEWSLETTER_LISTEN=0.0.0.0:8080
EXPOSE 8080
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/newsletter"]
