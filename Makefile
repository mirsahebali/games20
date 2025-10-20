.PHONY: all build flappy_bird

flappy-bird:
	cargo run --bin flappy-bird

all:
	cargo run

build:
	cargo build --release


