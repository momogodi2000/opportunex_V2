FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends perl make
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p opportunex-dons

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 opportunex && install -d -o opportunex /data
COPY --from=build /src/target/release/opportunex-dons /usr/local/bin/opportunex-dons
USER opportunex
EXPOSE 8090
CMD ["opportunex-dons"]
