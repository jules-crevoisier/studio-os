import { FileQuestion } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type FormTemplate } from '../api'

export function FormsPage() {
  const [forms, setForms] = useState<FormTemplate[]>([])
  useEffect(() => { api.formTemplates().then(setForms) }, [])
  return (
    <div className="page">
      <div className="page-narrow">
        <div className="card list-rows">
          {forms.map((f) => {
            const n = f.sections.reduce((a, s) => a + s.questions.length, 0)
            return (
              <div key={f.id} className="list-row" style={{ cursor: 'default' }}>
                <FileQuestion size={15} className="muted" />
                <span style={{ flex: 1 }}>{f.title}</span>
                <span className="muted small">{f.sections.length} sections · {n} questions</span>
              </div>
            )
          })}
        </div>
        <p className="faint small" style={{ marginTop: 16 }}>
          Les questionnaires partent automatiquement avec le process : le lien client se copie depuis la fiche du client.
        </p>
      </div>
    </div>
  )
}
