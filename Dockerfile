FROM rust:1-trixie AS build

WORKDIR /opt/ibuki

RUN apt-get update && apt-get install -y --no-install-recommends cmake clang libclang-dev pkg-config && rm -rf /var/lib/apt/lists/*

COPY rust-toolchain.toml .

RUN rustup toolchain install

COPY . .

RUN cargo build --release --locked

FROM debian:trixie-slim

LABEL org.opencontainers.image.source="https://github.com/Deivu/Ibuki"

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/ibuki

COPY --from=build /opt/ibuki/target/release/ibuki /opt/ibuki/ibuki

ENTRYPOINT ["./ibuki"]
