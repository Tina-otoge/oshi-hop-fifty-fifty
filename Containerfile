# Dev/build image for slop-doodlejump.
# fedora:45 matches the host glibc, so the container-built binary runs on the host.
FROM fedora:45

RUN dnf install -y --setopt=install_weak_deps=False \
        gcc gcc-c++ cmake ninja-build make pkgconf-pkg-config git curl ca-certificates \
        libX11-devel libXrandr-devel libXcursor-devel libXi-devel mesa-libGL-devel \
        openal-soft-devel freetype-devel flac-devel libvorbis-devel libogg-devel systemd-devel \
        alsa-lib-devel ffmpeg-free \
    && dnf clean all

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    CMAKE_POLICY_VERSION_MINIMUM=3.5

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --profile minimal --default-toolchain stable \
        --component clippy --component rustfmt

# Builds run with --userns=keep-id (container uid == host uid), so the toolchain
# dirs must be writable by that non-root uid.
RUN chmod -R a+rwX /usr/local/cargo /usr/local/rustup

WORKDIR /work
