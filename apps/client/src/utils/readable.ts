export const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

const isNested = (value: unknown): boolean => typeof value === 'object' && value !== null

export const isFlat = (value: unknown): boolean => !isNested(value) || Object.values(value as object).every((item) => !isNested(item))

export const labelOf = (key: string, names: Map<string, string>): string => {
  if (names.has(key)) return names.get(key)!
  if (!/^[a-z][a-zA-Z0-9_]*$/.test(key)) return key

  const words = key
    .replace(/^untrusted(?=[A-Z])/, '')
    .replace(/(?<=.)(?:Id|_id)(s?)$/, '$1')
    .replace(/_/g, ' ')
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .replace(/\b(id|osc|ip|ai|url)\b/g, (word) => word.toUpperCase())

  return words.charAt(0).toUpperCase() + words.slice(1)
}

export const textOf = (value: unknown, names: Map<string, string>): string => {
  if (value === true) return 'Yes'
  if (value === false) return 'No'
  if (value === null || value === undefined || value === '') return 'Nothing'
  if (typeof value === 'number') return value.toLocaleString(undefined, { maximumFractionDigits: 3 })

  const text = String(value)
  if (names.has(text)) return names.get(text)!
  if (/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/.test(text) && !Number.isNaN(Date.parse(text))) return new Date(text).toLocaleString()

  return text.replace(/^\/avatar\/parameters\//, '')
}

const TITLE_KEYS = ['name', 'untrustedName', 'title', 'label']

export const titleKeyOf = (value: unknown): string | undefined => (isRecord(value) ? TITLE_KEYS.find((key) => typeof value[key] === 'string' && value[key]) : undefined)

const closeCutJson = (text: string): string => {
  const open: string[] = []
  let quoted = false
  let closed = ''

  for (let i = 0; i < text.length; i++) {
    const char = text[i]!
    if (quoted) {
      if (char === '\\') i++
      else if (char === '"') quoted = false
    } else if (char === '"') quoted = true
    else if (char === ',') closed = text.slice(0, i) + open.toReversed().join('')
    else if ('{['.includes(char)) {
      open.push(char === '{' ? '}' : ']')
      closed = text.slice(0, i + 1) + open.toReversed().join('')
    } else if ('}]'.includes(char)) {
      open.pop()
      closed = text.slice(0, i + 1) + open.toReversed().join('')
    }
  }

  return closed
}

export const parseAnswer = (text: string): { value: unknown; cut: boolean } => {
  const cut = text.endsWith('…')

  try {
    return { value: JSON.parse(cut && /^[[{]/.test(text) ? closeCutJson(text) : text), cut }
  } catch {
    return { value: text, cut }
  }
}
