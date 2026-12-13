export type StepStatus = 'locked' | 'ready' | 'in_progress' | 'done' | 'skipped'

export interface Studio { id: string; name: string; slug: string }
export interface Me {
  kind: 'member' | 'client'
  id: string
  name: string
  email: string
  studio: Studio
}
export interface Client {
  id: string
  name: string
  company: string | null
  email: string
  locale: string
}
export interface ProjectSummary {
  id: string
  client_id: string
  client_name: string
  name: string
  steps_total: number
  steps_done: number
  current_stage: string | null
}
export interface Step {
  key: string
  title: string
  stage: string
  kind: string
  audience: 'client' | 'studio'
  status: StepStatus
  finished_at: string | null
}
export interface ProjectDetail {
  id: string
  name: string
  client: Client
  stages: string[]
  steps: Step[]
}

export interface ProjectForm {
  step_key: string
  form_id: string
  token: string
  submitted_at: string | null
  profile: { scores: { key: string; low: string; high: string; value: number }[]; keywords: string[] } | null
}

async function call<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    ...init,
    headers: { 'content-type': 'application/json', ...init?.headers },
  })
  const body = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(body.error ?? `Erreur ${res.status}`)
  return body as T
}

const post = <T,>(path: string, data: unknown) =>
  call<T>(path, { method: 'POST', body: JSON.stringify(data) })

export const api = {
  me: () => call<Me>('/api/auth/me'),
  signup: (d: { studio_name: string; slug: string; name: string; email: string }) => post('/api/auth/signup', d),
  requestCode: (email: string) => post('/api/auth/request-code', { email, kind: 'member' }),
  verify: (email: string, code: string) => post<Me>('/api/auth/verify', { email, code, kind: 'member' }),
  logout: () => post('/api/auth/logout', {}),
  clients: (s: string) => call<Client[]>(`/api/studios/${s}/clients`),
  createClient: (s: string, c: { name: string; company?: string; email: string }) =>
    post<Client>(`/api/studios/${s}/clients`, c),
  projects: (s: string) => call<ProjectSummary[]>(`/api/studios/${s}/projects`),
  createProject: (s: string, p: { client_id: string; name: string; template: string }) =>
    post<ProjectDetail>(`/api/studios/${s}/projects`, p),
  project: (s: string, p: string) => call<ProjectDetail>(`/api/studios/${s}/projects/${p}`),
  forms: (s: string, p: string) => call<ProjectForm[]>(`/api/studios/${s}/projects/${p}/forms`),
  setStep: (s: string, p: string, key: string, status: StepStatus) =>
    post<ProjectDetail>(`/api/studios/${s}/projects/${p}/steps/${key}/status`, { status }),
}
