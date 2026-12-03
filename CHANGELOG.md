# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

- Collab gates (C5): `collab` gates listening (`stream.subscribe`, for `add_source_in`) and takes (`stream.record`, for `start_in`, which waits for the owners' consent) through weirdnet-songnotes `Stage`. While the collab app is closed, the stored host-signed certificate decides. A refusal carries the reasons and an Open in Collab link.
