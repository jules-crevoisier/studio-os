import type { ReactNode } from 'react'
import { EmptyState, Mock, type EmptyCard } from '../components/EmptyState'

interface SoonDef { title: string; text: string; cards: EmptyCard[] }

const L = Mock.Lines
const R = Mock.Row

/** Pages pas encore construites : même état vide que le reste, sans fausse action. */
export const SOON: Record<string, SoonDef> = {
  agenda: {
    title: 'Tous vos rendez-vous au même endroit',
    text: "Appels, échéances et jalons de tous vos clients, en semaine, en mois ou en frise.",
    cards: [
      { title: 'Ajout en un clic', text: "Cliquez sur une heure pour poser un appel, une échéance ou un jalon.", mock: <><R label="10:00  Appel Lumen" /><R label="14:30  Revue Norde" /><L widths={[70]} /></> },
      { title: 'Frise des projets', text: 'Les phases de chaque projet en barres que vous déplacez à la souris.', mock: <><L widths={[80, 55, 90]} /></> },
      { title: 'Synchronisé', text: 'Avec Google Agenda, lien de visio compris.', mock: <><R label="Google Agenda" pill="Connecté" done /><L widths={[60, 40]} /></> },
    ],
  },
  taches: {
    title: 'Les tâches du studio et des clients',
    text: 'Une liste ou un tableau, filtré par client, par personne ou par échéance.',
    cards: [
      { title: 'Liste ou tableau', text: 'À faire, en cours, fait : glissez les cartes.', mock: <><R label="Directions logo" /><R label="Palette couleurs" done /><R label="Présentation" /></> },
      { title: 'Sous-tâches', text: 'Découpez le travail et assignez chaque morceau.', mock: <><R label="Préparer le projet" /><R label="↳ Caler les dates" /><R label="↳ Ouvrir le dossier" /></> },
      { title: 'Temps passé', text: 'Le chrono suit chaque tâche pour mesurer la rentabilité.', mock: <><R label="Identité Lumen  3 h 20" /><L widths={[75, 45]} /></> },
    ],
  },
  finance: {
    title: "L'argent qui entre et qui sort",
    text: 'Factures payées et en attente, relances, et les abonnements du studio.',
    cards: [
      { title: 'Factures ouvertes', text: "Classées par ancienneté, avec relance depuis la ligne.", mock: <><R label="Lumen  1 200 €" pill="Payée" done /><R label="Norde  800 €" /><R label="Havre  2 400 €" /></> },
      { title: 'Encaissé par mois', text: "Comparez avec l'an dernier d'un coup d'œil.", mock: <><L widths={[30, 55, 45, 80]} /></> },
      { title: 'Abonnements', text: 'Vos logiciels, leur coût et leur prochain prélèvement.', mock: <><R label="Figma  15 €/mois" /><R label="Adobe  60 €/mois" /></> },
    ],
  },
  documents: { title: 'Vos documents, versionnés', text: 'Stratégies, briefs et présentations, partagés avec le client quand vous le décidez.', cards: [] },
  bibliotheque: { title: 'Tous vos fichiers', text: 'Glissez, rangez par dossier, partagez explicitement avec un client.', cards: [] },
  artefacts: { title: 'Mini-outils et prototypes', text: "Pages HTML, prototypes et outils créés avec l'IA, rangés par client.", cards: [] },
  boards: { title: 'Des moodboards qui se remplissent seuls', text: "À partir du quiz de découverte, des directions prêtes à retoucher et à faire voter.", cards: [] },
  canvas: { title: 'Une surface libre à plusieurs', text: 'Images, textes, post-it et flèches, avec les curseurs de chacun en direct.', cards: [] },
}

export function Soon({ id, icon, label }: { id: string; icon: ReactNode; label: string }) {
  const d = SOON[id]
  return (
    <div className="page">
      <EmptyState icon={icon} kicker={label} title={d.title} text={d.text} action={<button className="btn" disabled>Bientôt disponible</button>} cards={d.cards.length ? d.cards : undefined} />
    </div>
  )
}
