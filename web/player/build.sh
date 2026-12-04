#!/bin/sh
# Vercel build for the player (served at /play/, so its files go in dist/play).
exec sh ../build.sh frames-player dist/play
