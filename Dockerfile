# Alpine targets musl natively on each build platform.
FROM rust:1.101.0-alpine AS builder
RUN apk add --no-cache musl-dev
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --locked --release

FROM scratch
COPY --from=builder /build/target/release/whoami /whoami
USER 65532:65532
ENV PORT=3000
EXPOSE 3000
ENTRYPOINT ["/whoami"]
