# syntax=docker/dockerfile:1
# itaverso-server image (#30). Built by .github/workflows/server-image.yml from the repo root:
#   docker build -f crates/server/Dockerfile .
# Only the Cargo files and crates/ are in the build context (.dockerignore).
FROM rust:1.98.1-slim-bookworm AS build
# reqwest with rustls pulls in aws-lc-sys, which builds C with cmake and clang
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake clang pkg-config make perl \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p itaverso-server \
 && strip target/release/itaverso-server

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/itaverso-server /usr/local/bin/itaverso-server
# listen on every interface inside the container; Traefik in front terminates TLS
ENV ITAVERSO_ADDR=0.0.0.0:8080 \
    ITAVERSO_ALLOWED_ORIGINS=https://jonathanperis.dev
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/itaverso-server"]
