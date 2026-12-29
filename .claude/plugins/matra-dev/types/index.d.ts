export type Item = { number: number; title: string; author: string; branch?: string }
export type Work = { issues: number; pulls: number; items: Item[] }

declare module 'claude-code' {
  interface PluginState {
    'matra-dev': { work: Work | null; isHidden: boolean }
  }
}
