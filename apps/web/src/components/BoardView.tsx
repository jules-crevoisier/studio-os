import { ExternalLink, ImagePlus, Plus, RefreshCw, Star, ThumbsDown, ThumbsUp, Trash2, X } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { Board, BoardItem, Direction } from '../api'

/** Charge des polices Google Fonts à la demande (une seule fois par famille). */
export function useGoogleFonts(families: string[]) {
  const key = [...new Set(families)].sort().join('|')
  useEffect(() => {
    if (!key) return
    const id = `gf-${key}`
    if (document.getElementById(id)) return
    const link = document.createElement('link')
    link.id = id
    link.rel = 'stylesheet'
    link.href = `https://fonts.googleapis.com/css2?${key.split('|').map((f) => `family=${encodeURIComponent(f).replace(/%20/g, '+')}:wght@400;700`).join('&')}&display=swap`
    document.head.appendChild(link)
  }, [key])
}

type StudioActions = {
  onDeleteItem: (item: string) => void
  onMore: (direction: string) => Promise<unknown>
  onDeleteDirection: (direction: string) => void
  onAddItem: (url: string, direction: string | null) => Promise<unknown>
}
type ClientActions = {
  onVote: (item: string, vote: 'like' | 'dislike' | null) => void
  onChoose: (direction: string, comment: string) => Promise<unknown>
}

export function BoardView({ board, studio, client, readOnly }: {
  board: Board
  studio?: StudioActions
  client?: ClientActions
  /** Vue client depuis le studio : rien n'est cliquable. */
  readOnly?: boolean
}) {
  useGoogleFonts(board.directions.flatMap((d) => (d.fonts ? [d.fonts.display, d.fonts.body] : [])))
  const loose = board.items.filter((i) => !i.direction || !board.directions.some((d) => d.key === i.direction))
  const chosen = board.directions.find((d) => d.key === board.chosen_direction)

  return (
    <div className="board">
      {chosen && (
        <div className="card chosen-banner">
          <Star size={15} />
          <div>
            <strong>{client ? 'Vous avez choisi' : 'Le client a choisi'} « {chosen.name} »</strong>
            {board.chosen_comment && <p className="muted small">« {board.chosen_comment} »</p>}
          </div>
        </div>
      )}
      {board.directions.map((d, i) => (
        <DirectionBlock
          key={d.key}
          index={i}
          d={d}
          items={board.items.filter((x) => x.direction === d.key)}
          chosen={board.chosen_direction === d.key}
          locked={!!board.chosen_direction}
          studio={studio}
          client={client}
          readOnly={readOnly}
        />
      ))}
      {(loose.length > 0 || (studio && board.directions.length === 0)) && (
        <section className="direction">
          <header className="direction-head"><div><h2>Images</h2><p className="muted small">Ajoutées à la main, hors direction.</p></div></header>
          <Masonry items={loose} studio={studio} client={client} locked={!!board.chosen_direction} readOnly={readOnly} />
          {studio && <AddImage onAdd={(u) => studio.onAddItem(u, null)} />}
        </section>
      )}
    </div>
  )
}

function DirectionBlock({ index, d, items, chosen, locked, studio, client, readOnly }: {
  index: number; d: Direction; items: BoardItem[]; chosen: boolean; locked: boolean
  studio?: StudioActions; client?: ClientActions; readOnly?: boolean
}) {
  const [busy, setBusy] = useState(false)
  const [choosing, setChoosing] = useState(false)
  const [comment, setComment] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const likes = items.filter((i) => i.client_vote === 'like').length
  const dislikes = items.filter((i) => i.client_vote === 'dislike').length
  return (
    <section className={`direction ${chosen ? 'chosen' : ''}`}>
      <header className="direction-head">
        <span className="dir-letter">{String.fromCharCode(65 + index)}</span>
        <div>
          <h2>{d.name}{chosen && <span className="badge green" style={{ marginLeft: 8 }}><Star size={11} />Choisie</span>}</h2>
          <p className="muted small">{d.summary}</p>
        </div>
        <div className="dir-meta">
          {d.fit != null && studio && <span className="badge" title="Proximité avec le profil de marque issu du quiz">{d.fit} % du profil</span>}
          {(likes > 0 || dislikes > 0) && <span className="badge">{likes} <ThumbsUp size={11} /> · {dislikes} <ThumbsDown size={11} /></span>}
        </div>
      </header>

      <div className="dir-system">
        <div className="palette">
          {d.palette.map((s) => (
            <div key={s.hex} className="swatch" style={{ background: s.hex }}>
              <span style={{ color: contrast(s.hex) }}>{s.name}<small>{s.hex}</small></span>
            </div>
          ))}
        </div>
        {d.fonts && (
          <div className="specimen card">
            <div className="spec-aa" style={{ fontFamily: `'${d.fonts.display}', serif` }}>Aa</div>
            <div>
              <div style={{ fontFamily: `'${d.fonts.display}', serif`, fontSize: 20, lineHeight: '24px' }}>{d.fonts.display}</div>
              <p style={{ fontFamily: `'${d.fonts.body}', sans-serif` }} className="muted small">Texte courant en {d.fonts.body}. Une marque se reconnaît aussi à sa voix.</p>
            </div>
          </div>
        )}
      </div>

      <Masonry items={items} studio={studio} client={client} locked={locked} readOnly={readOnly} />

      {studio && (
        <div className="dir-actions">
          <button className="btn sm" disabled={busy} onClick={() => { setBusy(true); studio.onMore(d.key).finally(() => setBusy(false)) }}>
            <RefreshCw size={12} className={busy ? 'spin' : ''} />Plus d'images
          </button>
          <AddImage onAdd={(u) => studio.onAddItem(u, d.key)} />
          <button className="btn sm ghost" onClick={() => studio.onDeleteDirection(d.key)}><Trash2 size={12} />Retirer la direction</button>
        </div>
      )}
      {(client || readOnly) && !locked && (
        <div className="dir-actions">
          {!choosing ? (
            <button className="btn sm primary" disabled={readOnly} onClick={() => setChoosing(true)}><Star size={12} />Choisir cette direction</button>
          ) : (
            <div className="choose-box">
              <textarea className="textarea" rows={2} placeholder="Ce qui vous a convaincu, ce que vous voudriez retrouver… (facultatif)" value={comment} onChange={(e) => setComment(e.target.value)} />
              <div className="row-end">
                {err && <span className="error">{err}</span>}
                <button className="btn sm ghost" onClick={() => setChoosing(false)}>Annuler</button>
                <button className="btn sm primary" onClick={() => client?.onChoose(d.key, comment).catch((e) => setErr(e.message))}>Confirmer « {d.name} »</button>
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  )
}

function Masonry({ items, studio, client, locked, readOnly }: { items: BoardItem[]; studio?: StudioActions; client?: ClientActions; locked: boolean; readOnly?: boolean }) {
  if (!items.length) return <p className="faint small" style={{ margin: '4px 0 8px' }}>Pas encore d'images.</p>
  return (
    <div className="masonry">
      {items.map((it) => (
        <figure key={it.id} className={`tile ${it.client_vote ?? ''}`}>
          <img
            src={it.thumb ?? it.url}
            alt={it.caption}
            loading="lazy"
            style={it.width && it.height ? { aspectRatio: `${it.width} / ${it.height}` } : undefined}
            onError={(e) => { const img = e.currentTarget; if (it.thumb && img.src !== it.url) img.src = it.url }}
          />
          {it.client_vote && !client && (
            <span className={`vote-flag ${it.client_vote}`} title={it.client_comment ?? undefined}>
              {it.client_vote === 'like' ? <ThumbsUp size={11} /> : <ThumbsDown size={11} />}
            </span>
          )}
          <div className="tile-bar">
            {it.credit && (
              <a href={it.source_url ?? it.url} target="_blank" rel="noreferrer" title={it.caption}>
                {it.credit}<ExternalLink size={10} />
              </a>
            )}
            <span className="grow" />
            {studio && <button className="tile-btn" title="Retirer" onClick={() => studio.onDeleteItem(it.id)}><X size={12} /></button>}
            {(client || readOnly) && !locked && (
              <>
                <button className={`tile-btn ${it.client_vote === 'like' ? 'on-like' : ''}`} disabled={readOnly} title="J'aime" onClick={() => client?.onVote(it.id, it.client_vote === 'like' ? null : 'like')}><ThumbsUp size={12} /></button>
                <button className={`tile-btn ${it.client_vote === 'dislike' ? 'on-dislike' : ''}`} disabled={readOnly} title="Pas pour nous" onClick={() => client?.onVote(it.id, it.client_vote === 'dislike' ? null : 'dislike')}><ThumbsDown size={12} /></button>
              </>
            )}
          </div>
        </figure>
      ))}
    </div>
  )
}

function AddImage({ onAdd }: { onAdd: (url: string) => Promise<unknown> }) {
  const [open, setOpen] = useState(false)
  const [url, setUrl] = useState('')
  const [err, setErr] = useState<string | null>(null)
  if (!open) return <button className="btn sm" onClick={() => setOpen(true)}><ImagePlus size={12} />Ajouter une image</button>
  return (
    <form className="add-image" onSubmit={(e) => { e.preventDefault(); setErr(null); onAdd(url).then(() => { setUrl(''); setOpen(false) }, (x) => setErr(x.message)) }}>
      <input className="input" autoFocus placeholder="https://… (adresse d'une image)" value={url} onChange={(e) => setUrl(e.target.value)} />
      <button className="btn sm primary" disabled={!url.trim()}><Plus size={12} /></button>
      <button type="button" className="btn sm ghost" onClick={() => setOpen(false)}><X size={12} /></button>
      {err && <span className="error">{err}</span>}
    </form>
  )
}

/** Texte noir ou blanc selon la luminance de la couleur de fond. */
function contrast(hex: string) {
  const n = parseInt(hex.slice(1), 16)
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255]
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? '#111' : '#fff'
}
