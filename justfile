name := 'cosmic-applet-monochrome-mediacontrol'
appid := 'io.github.chocomilkest.MonochromeMediaControl'
prefix := env('HOME') / '.local'

build:
    cargo build --release

run:
    cargo run

install: build
    install -Dm755 target/release/{{name}} "{{prefix}}/bin/{{name}}"
    install -Dm644 resources/{{appid}}.desktop "{{prefix}}/share/applications/{{appid}}.desktop"

uninstall:
    rm -f "{{prefix}}/bin/{{name}}" "{{prefix}}/share/applications/{{appid}}.desktop"
