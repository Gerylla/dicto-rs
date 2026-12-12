# ── Bauen ────────────────────────────────────────────────────────────
FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY runtime ./runtime
RUN cargo build --release --locked

# ── Ausführen ────────────────────────────────────────────────────────
FROM debian:bookworm-slim
RUN useradd --system --uid 10001 dicto && mkdir -p /app /data && chown dicto /data
COPY --from=build /src/target/release/dicto /usr/local/bin/dicto
# Beispiel-App, damit das Image sofort etwas zeigt. Eigene App: Ordner nach /app mounten.
COPY examples/dashboard /app
USER dicto
VOLUME ["/data"]
EXPOSE 8080
ENV DICTO_LANG=en
CMD ["dicto", "serve", "/app/app.dicto", "--host", "0.0.0.0", "--port", "8080", "--data", "/data"]
