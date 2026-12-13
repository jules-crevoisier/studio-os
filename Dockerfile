# Image unique : l'API Rust sert aussi le front compilé plus tard (phase socle : API seule).
FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --release -p studio-api

FROM debian:stable-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/studio-api /usr/local/bin/studio-api
ENV BIND=0.0.0.0:8080
EXPOSE 8080
CMD ["studio-api"]
