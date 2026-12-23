import cargo from '../../Cargo.toml?raw'

export const VERSION = cargo.match(/^version = "(.+)"/m)![1]
export const GITHUB = 'https://github.com/diguo520/Jexo'
export const RELEASES = `${GITHUB}/releases`
export const DMG = `${RELEASES}/latest/download/Jexo.dmg`
export const SETUP = `${RELEASES}/latest/download/Jexo-Setup.exe`
export const TARBALL = `${RELEASES}/latest/download/Jexo-linux-x64.tar.gz`
