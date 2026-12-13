import type { ReactNode } from 'react'

/**
 * Rendu Markdown minimal et sûr (aucun HTML injecté) : titres, paragraphes,
 * listes, citations, séparateurs, images, gras, italique, code, liens http(s).
 */
export function Markdown({ text, className = 'md' }: { text: string; className?: string }) {
  return <div className={className}>{blocks(text)}</div>
}

const safeUrl = (u: string) => (/^(https?:\/\/|\/api\/files\/)/.test(u) ? u : undefined)

function blocks(text: string): ReactNode[] {
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  const out: ReactNode[] = []
  let i = 0
  let k = 0
  while (i < lines.length) {
    const line = lines[i]
    if (!line.trim()) { i++; continue }
    const h = line.match(/^(#{1,3})\s+(.*)$/)
    if (h) {
      const Tag = (['h1', 'h2', 'h3'] as const)[h[1].length - 1]
      out.push(<Tag key={k++}>{inline(h[2])}</Tag>)
      i++
      continue
    }
    if (/^(-{3,}|\*{3,})\s*$/.test(line)) { out.push(<hr key={k++} />); i++; continue }
    const img = line.match(/^!\[([^\]]*)\]\(([^)\s]+)\)\s*$/)
    if (img) {
      const src = safeUrl(img[2])
      out.push(src ? <figure key={k++}><img src={src} alt={img[1]} loading="lazy" />{img[1] && <figcaption>{img[1]}</figcaption>}</figure> : null)
      i++
      continue
    }
    if (/^>\s?/.test(line)) {
      const buf: string[] = []
      while (i < lines.length && /^>\s?/.test(lines[i])) buf.push(lines[i++].replace(/^>\s?/, ''))
      out.push(<blockquote key={k++}>{inline(buf.join(' '))}</blockquote>)
      continue
    }
    if (/^\s*[-*]\s+/.test(line)) {
      const items: string[] = []
      while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) items.push(lines[i++].replace(/^\s*[-*]\s+/, ''))
      out.push(<ul key={k++}>{items.map((t, j) => <li key={j}>{inline(t)}</li>)}</ul>)
      continue
    }
    if (/^\s*\d+[.)]\s+/.test(line)) {
      const items: string[] = []
      while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) items.push(lines[i++].replace(/^\s*\d+[.)]\s+/, ''))
      out.push(<ol key={k++}>{items.map((t, j) => <li key={j}>{inline(t)}</li>)}</ol>)
      continue
    }
    const buf: string[] = []
    while (i < lines.length && lines[i].trim() && !/^(#{1,3}\s|>|\s*[-*]\s|\s*\d+[.)]\s|!\[|-{3,}\s*$)/.test(lines[i])) buf.push(lines[i++])
    if (!buf.length) { buf.push(lines[i++]) }
    out.push(<p key={k++}>{inline(buf.join(' '))}</p>)
  }
  return out
}

function inline(text: string): ReactNode[] {
  const out: ReactNode[] = []
  const re = /(\*\*([^*]+)\*\*|\*([^*]+)\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\))/g
  let last = 0
  let m: RegExpExecArray | null
  let k = 0
  while ((m = re.exec(text))) {
    if (m.index > last) out.push(text.slice(last, m.index))
    if (m[2]) out.push(<strong key={k++}>{m[2]}</strong>)
    else if (m[3]) out.push(<em key={k++}>{m[3]}</em>)
    else if (m[4]) out.push(<code key={k++}>{m[4]}</code>)
    else if (m[5]) {
      const href = safeUrl(m[6])
      out.push(href ? <a key={k++} href={href} target="_blank" rel="noreferrer noopener">{m[5]}</a> : m[5])
    }
    last = m.index + m[0].length
  }
  if (last < text.length) out.push(text.slice(last))
  return out
}
