import { Plus, Users } from 'lucide-react'
import type { ProjectSummary } from '../api'
import { EmptyState, Mock } from '../components/EmptyState'
import { Pastille, PhaseBar } from '../components/PhaseBar'
import { navigate } from '../router'

const today = () => {
  const s = new Date().toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
  return s.charAt(0).toUpperCase() + s.slice(1)
}

export function Home({ firstName, projects, onNewClient }: { firstName: string; projects: ProjectSummary[]; onNewClient: () => void }) {
  return (
    <div className="page">
      <div className="greet">
        <div className="date">{today()}</div>
        <h1>Bonjour {firstName}, voici votre studio</h1>
      </div>

      {projects.length === 0 ? (
        <EmptyState
          icon={<Users size={14} />}
          kicker="Clients"
          title="Chaque client, du premier appel à la livraison"
          text="Un client, c'est un projet qui suit votre process et un espace à lui. L'accueil montre où en est chacun."
          action={<button className="btn primary" onClick={onNewClient}><Plus size={14} />Nouveau client</button>}
          cards={[
            {
              title: 'Le process mène le projet',
              text: 'Les phases et leurs étapes viennent de votre process. Chaque étape indique qui doit agir.',
              mock: <><Mock.Row label="Quiz de découverte" pill="Rempli" done /><Mock.Row label="Proposition" pill="Acceptée" done /><Mock.Row label="Contrat" /></>,
            },
            {
              title: 'Le client répond chez lui',
              text: 'Il valide, commente et paie dans un espace à votre nom. Vous êtes prévenu à chaque réponse.',
              mock: <><Mock.Row label="Moodboard, direction B" pill="Validé" done /><Mock.Lines widths={[90, 60]} /><Mock.Row label="Round de design 1" /></>,
            },
            {
              title: 'Tout le monde sur une page',
              text: "Dès vos premiers clients, l'accueil affiche chaque projet et sa phase en cours.",
              mock: <><Mock.Bar name="Lumen" color="#3b82f6" filled={2} phase="Design" /><Mock.Bar name="Norde" color="#a855f7" filled={1} phase="Stratégie" /><Mock.Bar name="Havre" color="#22c55e" filled={4} phase="Livraison" /></>,
            },
          ]}
        />
      ) : (
        <div className="page-narrow">
          <div className="client-rows">
            {projects.map((p) => (
              <button key={p.id} className="card client-row" onClick={() => navigate(`/clients/${p.client_id}`)}>
                <Pastille name={p.client_name} color={p.client_color} />
                <div className="who"><strong>{p.client_name}</strong><span>{p.name}</span></div>
                <PhaseBar phases={p.phases} color={p.client_color} />
                <div className="phase">{p.current_phase ?? <span className="badge green">Terminé</span>}</div>
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}
