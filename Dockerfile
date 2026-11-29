FROM rust:1-trixie AS build

WORKDIR /opt/ibuki

RUN apt-get update && apt-get install -y --no-install-recommends cmake clang libclang-dev pkg-config && rm -rf /var/lib/apt/lists/*

COPY rust-toolchain.toml .

RUN rustup toolchain install

COPY . .

RUN --mount=type=secret,id=impero_token,required=true \
    GIT_CONFIG_COUNT=1 \
    GIT_CONFIG_KEY_0="url.https://x-access-token:$(cat /run/secrets/impero_token)@github.com/Deivu/.insteadOf" \
    GIT_CONFIG_VALUE_0="https://github.com/Deivu/" \
    CARGO_NET_GIT_FETCH_WITH_CLI=true \
    cargo build --release --locked

FROM debian:trixie-slim

LABEL org.opencontainers.image.source="https://github.com/Deivu/Ibuki"

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/ibuki

COPY --from=build /opt/ibuki/target/release/ibuki /opt/ibuki/ibuki

ENTRYPOINT ["./ibuki"]
