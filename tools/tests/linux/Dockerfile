FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
RUN apt-get -o Acquire::Retries=3 -qq update \
    && DEBIAN_FRONTEND=noninteractive apt-get -y --no-install-recommends install \
        cargo rustc clang-21 gcc libc6-dev git ca-certificates \
    && clang-21 --version | grep -F "clang version 21.1.8"
ENV NOVA_CLANG=clang-21
WORKDIR /nova
