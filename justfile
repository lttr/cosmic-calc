name := 'cosmic-calc'
appid := 'com.lukastrumm.CosmicCalc'

rootdir := ''
prefix := '/usr'
cargo-target-dir := env('CARGO_TARGET_DIR', 'target')

appdata := appid + '.metainfo.xml'
desktop := appid + '.desktop'
icon-svg := appid + '.svg'

cli-name := 'calc'

base-dir := absolute_path(clean(rootdir / prefix))
appdata-dst := base-dir / 'share' / 'appdata' / appdata
bin-dst := base-dir / 'bin' / name
cli-bin-dst := base-dir / 'bin' / cli-name
desktop-dst := base-dir / 'share' / 'applications' / desktop
icons-dst := base-dir / 'share' / 'icons' / 'hicolor'
icon-svg-dst := icons-dst / 'scalable' / 'apps'

default: build-release

clean:
    cargo clean

build-debug *args:
    cargo build --locked {{args}}

build-release *args: (build-debug '--release' args)

check *args:
    cargo clippy --all-features --locked {{args}} -- -W clippy::pedantic

run *args:
    env RUST_BACKTRACE=full cargo run --release --locked {{args}}

install:
    install -Dm0755 {{ cargo-target-dir / 'release' / name }} {{bin-dst}}
    install -Dm0644 {{ 'resources' / desktop }} {{desktop-dst}}
    install -Dm0644 {{ 'resources' / appdata }} {{appdata-dst}}
    install -Dm0644 {{ 'resources' / 'icons' / 'hicolor' / 'scalable' / 'apps' / 'icon.svg' }} {{ icon-svg-dst / icon-svg }}

uninstall:
    rm {{bin-dst}} {{desktop-dst}} {{appdata-dst}} {{ icon-svg-dst / icon-svg }}

build-cli *args:
    cargo build --release --locked --bin {{cli-name}} {{args}}

install-cli: build-cli
    install -Dm0755 {{ cargo-target-dir / 'release' / cli-name }} {{cli-bin-dst}}

uninstall-cli:
    rm {{cli-bin-dst}}

user-bin-dst := home_directory() / '.local' / 'bin' / cli-name

install-cli-user: build-cli
    install -Dm0755 {{ cargo-target-dir / 'release' / cli-name }} {{user-bin-dst}}

uninstall-cli-user:
    rm {{user-bin-dst}}
