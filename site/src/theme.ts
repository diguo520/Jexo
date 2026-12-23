import { useSyncExternalStore } from 'react'
import { isDark, onSchemeChange } from './scheme'

export const useDark = () => useSyncExternalStore(onSchemeChange, isDark, () => false)
