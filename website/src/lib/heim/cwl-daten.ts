// CWL-Seite „Spielplan“ (Lauf vereinsheim-rest/cwl, 21.12.2026): reine Regeln für die Tafel auf /coc/cwl.
// Daten wie bisher aus /api/sideclans (Saison, Liga, Platz) – hier wird nur umgeformt, nichts dazuerfunden.
// Geprüft in tests/cwl.test.ts; bitte nur typentfernbares TypeScript (node --test).

// Eigene Monatsliste statt Import aus daten.ts: node --test braucht die Endung .ts, svelte-check verbietet sie.
const MONAT = ['Januar', 'Februar', 'März', 'April', 'Mai', 'Juni', 'Juli', 'August', 'September', 'Oktober', 'November', 'Dezember'];

export interface CwlStand {
    season: string;
    league_id: number | null;
    league_name: string | null;
    rank: number | null;
}

/** „Champion League III“ → „Champion III“, „Legend League“ → „Legend“, „Unranked“/leer → „ohne Liga“. */
export function ligaKurz(name: string | null | undefined): string {
    if (!name || name === 'Unranked') return 'ohne Liga';
    return name.replace(/\s*League\b/, '').trim();
}

/** „2026-12“ → { kurz: „Dez.“, lang: „Dezember 2026“, monat: „Dezember“, jahr: „2026“ } (unbekanntes Format bleibt stehen). */
export function saisonName(season: string): { kurz: string; lang: string; monat: string; jahr: string } {
    const m = /^(\d{4})-(\d{2})$/.exec(season);
    const i = m ? Number(m[2]) - 1 : -1;
    if (!m || i < 0 || i > 11) return { kurz: season, lang: season, monat: season, jahr: '' };
    const monat = MONAT[i];
    const kurz = monat.length <= 4 ? monat : `${monat.slice(0, 3)}.`;
    return { kurz, lang: `${monat} ${m[1]}`, monat, jahr: m[1] };
}

/** Die Spalten des Spielplans: die neuesten `n` Saisons, die bei irgendeinem gezeigten Clan vorkommen (neueste zuerst). */
export function spalten(verlaeufe: CwlStand[][], n = 5): string[] {
    const alle = new Set<string>();
    for (const v of verlaeufe) for (const s of v.slice(0, n)) if (s.season) alle.add(s.season);
    return [...alle].sort((a, b) => (a < b ? 1 : a > b ? -1 : 0)).slice(0, n);
}

/** Auf- oder Abstieg zwischen den beiden neuesten Einträgen (höhere league_id = bessere Liga, wie bisher). */
export function trend(verlauf: CwlStand[]): 'auf' | 'ab' | 'gleich' | null {
    if (verlauf.length < 2) return null;
    const jetzt = verlauf[0].league_id;
    const vorher = verlauf[1].league_id;
    if (!jetzt || !vorher) return null;
    return jetzt > vorher ? 'auf' : jetzt < vorher ? 'ab' : 'gleich';
}

/** Wie viele der gezeigten Clans in ihrer neuesten Saison auf- bzw. abgestiegen sind. */
export function bilanz(verlaeufe: CwlStand[][]): { auf: number; ab: number } {
    let auf = 0;
    let ab = 0;
    for (const v of verlaeufe) {
        const t = trend(v);
        if (t === 'auf') auf++;
        else if (t === 'ab') ab++;
    }
    return { auf, ab };
}

/** „1 Clan“ / „29 Clans“, „1 Aufstieg“ / „6 Aufstiege“ … */
export function anzahl(n: number, eins: string, mehr: string): string {
    return `${n} ${n === 1 ? eins : mehr}`;
}

/** Sprunganker für eine Clanfamilie aus ihrem Tag („#2YUPV0UYC“ → „familie-2YUPV0UYC“). */
export const anker = (tag: string) => 'familie-' + tag.replace(/[^0-9A-Za-z]/g, '');
