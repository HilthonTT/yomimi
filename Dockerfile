# syntax=docker/dockerfile:1
#
# Two images:
#   docker build -t yomimi .                     the app, used from a browser
#   docker build -t yomimi-cli --target cli .    only the command line, much smaller

FROM rust:1-trixie AS rust
WORKDIR /src

# ---- the command line --------------------------------------------------------------------

FROM rust AS cli-build
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=yomimi-cli-target \
    cargo build --release --locked -p yomimi-cli \
    && install -D target/release/yomimi-cli /out/yomimi-cli

FROM debian:trixie-slim AS cli
LABEL org.opencontainers.image.title="yomimi-cli" \
      org.opencontainers.image.source="https://github.com/HilthonTT/yomimi" \
      org.opencontainers.image.licenses="MIT"
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --no-create-home --home-dir /config yomimi \
    && install -d -o yomimi -g yomimi /config /downloads
COPY LICENSE /usr/share/doc/yomimi/LICENSE
COPY --from=cli-build /out/yomimi-cli /usr/local/bin/
ENV HOME=/config \
    YOMIMI_DATA_DIR=/config/app.yomimi.desktop \
    YOMIMI_DOWNLOAD_DIR=/downloads
USER yomimi
VOLUME ["/config", "/downloads"]
ENTRYPOINT ["tini", "--", "yomimi-cli"]
CMD ["--help"]

# ---- the app -----------------------------------------------------------------------------

FROM rust AS app-build
ARG TRUNK_VERSION=0.22.3
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libayatana-appindicator3-dev libdbus-1-dev librsvg2-dev libssl-dev \
        libwebkit2gtk-4.1-dev libxdo-dev xz-utils \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown
RUN set -eu; \
    case "$(uname -m)" in \
        x86_64) sum=755255661b7742c87dcf7f966d71c5b0b36cc45ab937305f3a5d297c46f5e797 ;; \
        aarch64) sum=daa2bc863f4efd682f0b7497f7e2f798072e36d76a127993b5a8c37eba6fb67f ;; \
        *) echo "unsupported processor: $(uname -m)" >&2; exit 1 ;; \
    esac; \
    curl -fsSL --retry 3 -o /tmp/trunk.tar.gz \
        "https://github.com/trunk-rs/trunk/releases/download/v$TRUNK_VERSION/trunk-$(uname -m)-unknown-linux-gnu.tar.gz"; \
    echo "$sum  /tmp/trunk.tar.gz" | sha256sum -c -; \
    tar -xzf /tmp/trunk.tar.gz -C /usr/local/bin trunk; \
    rm /tmp/trunk.tar.gz
COPY scripts/fetch-ffmpeg.sh scripts/
RUN ./scripts/fetch-ffmpeg.sh
COPY . .
# Optional default client IDs, as in the release builds.
ARG YOMIMI_ANILIST_CLIENT_ID=
ARG YOMIMI_SIMKL_CLIENT_ID=
# Trunk downloads a few tools and gives up when that's slow, so it gets more than one try.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/root/.cache/trunk \
    --mount=type=cache,target=/src/target,id=yomimi-app-target \
    for try in 1 2 3; do \
        trunk build --release --cargo-profile ui-release && break; \
        [ "$try" != 3 ] || exit 1; \
    done \
    && cargo build --release --locked -p yomimi --features tauri/custom-protocol \
    && install -D -t /out target/release/yomimi target/release/ffmpeg target/release/ffprobe

FROM debian:trixie-slim AS app
LABEL org.opencontainers.image.title="yomimi" \
      org.opencontainers.image.source="https://github.com/HilthonTT/yomimi" \
      org.opencontainers.image.licenses="MIT AND GPL-3.0-or-later"
# The app needs a screen even when it's only used from a browser. Xvnc is a virtual one, and
# noVNC shows it in a browser when YOMIMI_DESKTOP=1.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates curl dbus fonts-noto-cjk libayatana-appindicator3-1 librsvg2-common \
        libwebkit2gtk-4.1-0 libxdo3 matchbox-window-manager novnc tigervnc-standalone-server \
        tigervnc-tools tini tzdata websockify \
    && rm -rf /var/lib/apt/lists/* \
    && install -d /config /downloads /manga /anime
COPY LICENSE /usr/share/doc/yomimi/LICENSE
COPY --from=app-build /out/ /opt/yomimi/
COPY --from=cli-build /out/yomimi-cli /usr/local/bin/
COPY --chmod=755 docker/entrypoint.sh /usr/local/bin/yomimi-entrypoint
ENV HOME=/config \
    XDG_DATA_HOME=/config \
    XDG_CACHE_HOME=/config/cache \
    XDG_CONFIG_HOME=/config/settings \
    YOMIMI_DATA_DIR=/config/app.yomimi.desktop \
    YOMIMI_DOWNLOAD_DIR=/downloads \
    YOMIMI_MANGA_DIR=/manga \
    YOMIMI_ANIME_DIR=/anime \
    YOMIMI_REMOTE_PORT=43210 \
    LIBGL_ALWAYS_SOFTWARE=1 \
    WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    WEBKIT_DISABLE_DMABUF_RENDERER=1
VOLUME ["/config", "/downloads"]
EXPOSE 43210 6080
HEALTHCHECK --start-period=60s --interval=60s --timeout=10s \
    CMD curl -fso /dev/null "http://127.0.0.1:$YOMIMI_REMOTE_PORT/login" \
        || curl -fsko /dev/null "https://127.0.0.1:$YOMIMI_REMOTE_PORT/login"
ENTRYPOINT ["tini", "-g", "--", "yomimi-entrypoint"]
