# Build from the repository root. No secrets or databases in the image.
FROM rust:1.90-bookworm AS build
WORKDIR /src
COPY . .
RUN rustup target add wasm32-unknown-unknown && \
    cargo build --locked --release --features server,browser && \
    cargo build --locked --release --target wasm32-unknown-unknown --lib --features browser && \
    mkdir /bundle && \
    target/release/alpha app build core examples/inventory-app/client.alpha target/wasm32-unknown-unknown/release/alpha_lang.wasm /bundle/inventory.html --api examples/inventory-app/client.api.json
FROM caddy:2.10.2 AS proxy
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 && rm -rf /var/lib/apt/lists/* && useradd --system --create-home --uid 10001 alpha
WORKDIR /app
COPY --from=build /src/target/release/alpha /usr/local/bin/alpha
COPY --from=proxy /usr/bin/caddy /usr/local/bin/caddy
COPY --from=build /bundle/inventory.html /app/inventory.html
COPY examples/inventory-app/server.alpha examples/inventory-app/server-postgres.json examples/inventory-app/host-postgres.json /app/
COPY examples/inventory-app/cloud/Caddyfile examples/inventory-app/cloud/start.sh /app/
RUN chmod 0555 /app/start.sh && chown -R alpha:alpha /app
USER alpha
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/app/start.sh"]
