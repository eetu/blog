# syntax=docker/dockerfile:1
# The backend as a static binary on scratch, serving the built frontend.
#   podman build -t blog .

# The tag matches frontend/.node-version. Yarn is vendored and run by node.
FROM node:26-alpine AS frontend
WORKDIR /app
COPY frontend/package.json frontend/yarn.lock frontend/.yarnrc.yml ./
COPY frontend/.yarn/releases ./.yarn/releases
RUN node .yarn/releases/yarn-*.cjs install --immutable
COPY frontend ./
RUN node .yarn/releases/yarn-*.cjs build

FROM rust:1-alpine AS dependencies
RUN apk add --no-cache musl-dev
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/
COPY integration/Cargo.toml integration/
# Empty crates: the dependencies stay cached until a manifest changes. They use none of them, so
# cargo's warnings mean nothing here.
RUN mkdir -p backend/src integration/src \
    && echo 'fn main() {}' >backend/src/main.rs \
    && touch backend/src/lib.rs integration/src/lib.rs \
    && CARGO_BUILD_WARNINGS=allow cargo build --release --locked -p blog-backend

FROM dependencies AS backend
COPY backend ./backend
RUN touch backend/src/main.rs backend/src/lib.rs \
    && cargo build --release --locked -p blog-backend

FROM scratch AS blog
WORKDIR /app
LABEL org.opencontainers.image.source="https://github.com/eetu/blog"
LABEL org.opencontainers.image.description="captain's blog: a small blog for people who share a sign-in"
COPY --from=backend /app/target/release/blog-backend ./
COPY --from=frontend /app/dist ./dist
ENV STATIC_DIR=./dist BLOG_BIND=0.0.0.0:3010
USER 1000
EXPOSE 3010
CMD ["./blog-backend"]
