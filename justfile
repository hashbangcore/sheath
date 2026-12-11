mod dist

publish:
    just  release-info
    just  release-build
    cargo publish --allow-dirty

release-info:
    just dist::info

release-build:
    just dist::tag
    just dist::build
    just dist::artifacts
    just dist::checksum
    just dist::upload
