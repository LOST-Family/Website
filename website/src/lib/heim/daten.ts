// Startseite „Vereinsheim“ (21.12.2026): Daten und reine Rechenregeln.
// Nur Quellen, die es schon gibt: Website-Backend (/api/*), die statischen
// Ranglisten (/ranglisten.json), das öffentliche Discord-Widget (connect-src
// discord.com steht in der CSP) und der Eventkalender als Regel.
// Die reinen Funktionen (Kalender, Tageszeile, Ligaleiter …) prüft
// tests/vereinsheim.test.ts; bitte nur typentfernbares TypeScript (node --test).

import { ladeAufnahme } from './aufnahme.ts';

export type Spiel = 'coc' | 'cr' | 'bs';

export interface SpielVorlage {
    typ: Spiel;
    name: string;
    einheit: string;
    kapazitaet: number;
}

export const SPIELE: SpielVorlage[] = [
    { typ: 'coc', name: 'Clash of Clans', einheit: 'Clans', kapazitaet: 50 },
    { typ: 'cr', name: 'Clash Royale', einheit: 'Clans', kapazitaet: 50 },
    { typ: 'bs', name: 'Brawl Stars', einheit: 'Clubs', kapazitaet: 30 },
];

export const FAMILY_ID = '733857906117574717';
export const BEWERBUNG_ID = '1108449987827876022';
/** Einladung in den Bewerbungs-Discord, falls das Widget keine liefert. */
export const EINLADUNG = 'https://discord.com/invite/y9uypnc6';

export interface Clan {
    typ: Spiel;
    name: string;
    tag: string;
    wappen: Wappen | null;
    mitglieder: number | null;
    kapazitaet: number;
    frei: number | null;
    /** CoC: echte Aufnahmebedingung (aufnahme.ts), nie der Wert aus dem Spiel */
    aufnahme: string | null;
    pokaleAb: number | null;
    liga: string | null;
    serie: number | null;
    /** Pfad ohne führenden Schrägstrich, für die SPA-Navigation */
    pfad: string;
}

export interface SpielDaten extends SpielVorlage {
    clans: Clan[];
    fehler: boolean;
}

export interface Wappen {
    src: string;
    srcset?: string;
}

// ---------------------------------------------------------------- Wappen
const COC_WAPPEN = /^(https:\/\/api-assets\.clashofclans\.com\/badges\/)\d+(\/.+)$/;
/** Wappen in passender Größe (CoC kennt 70/200/512), andere Spiele unverändert. */
export function wappen(url: string | null | undefined, groesse = 70): Wappen | null {
    if (!url) return null;
    const m = COC_WAPPEN.exec(url);
    if (!m) return { src: url };
    const stufe = groesse <= 70 ? 70 : 200;
    return { src: `${m[1]}${stufe}${m[2]}`, srcset: `${m[1]}70${m[2]} 70w, ${m[1]}200${m[2]} 200w, ${m[1]}512${m[2]} 512w` };
}

/** Bedingung auf dem Wimpel: CoC aus der Discord-Übersicht, CR/BS nach Trophäen. */
export function bedingung(c: Pick<Clan, 'typ' | 'aufnahme' | 'pokaleAb'>): string | null {
    if (c.typ === 'coc') return c.aufnahme;
    return c.pokaleAb ? `ab ${zahl(c.pokaleAb)} Pok.` : null;
}

export function freiText(frei: number | null): string {
    if (frei === null) return '';
    return frei <= 0 ? 'voll' : `${frei} frei`;
}

/** „9 Clans, 22 Plätze frei“ */
export function spielZeile(s: { einheit: string; clans: { frei: number | null }[] }): string {
    const frei = s.clans.reduce((n, c) => n + Math.max(0, c.frei ?? 0), 0);
    return `${s.clans.length} ${s.einheit}, ${frei} ${frei === 1 ? 'Platz' : 'Plätze'} frei`;
}

// ---------------------------------------------------------------- CWL-Leiter
/** Supercell-Ligen der Clankriegsliga von oben nach unten. */
export const LEITER: string[] = [
    'Legend League',
    ...['Titan', 'Champion', 'Master', 'Crystal', 'Gold', 'Silver', 'Bronze'].flatMap((l) =>
        ['I', 'II', 'III'].map((s) => `${l} League ${s}`),
    ),
];

export interface Stufe {
    liga: string;
    /** Dateiname-Teil des Icons, z. B. „Titan_2“ */
    icon: string;
    clans: Clan[];
}

/** Liganame → Icon-Schlüssel wie in CWLPage.svelte (Icon_HV_CWL_<Stufe>_<Zahl>.png). */
export function ligaIconSchluessel(name: string): string | null {
    const m = /^(\w+) League(?: (I{1,3}))?$/.exec(name);
    if (!m) return null;
    const n = m[2] === 'II' ? 2 : m[2] === 'III' ? 3 : 1;
    return `${m[1]}_${n}`;
}

/** Von der besten bis zur schlechtesten besetzten Liga, leere Stufen dazwischen mit leerer Clanliste. */
export function leiter(clans: Clan[]): Stufe[] {
    const besetzt = clans.filter((c) => c.liga && LEITER.includes(c.liga));
    if (!besetzt.length) return [];
    const idx = besetzt.map((c) => LEITER.indexOf(c.liga as string));
    const oben = Math.min(...idx);
    const unten = Math.max(...idx);
    return LEITER.slice(oben, unten + 1).map((liga) => ({
        liga,
        icon: ligaIconSchluessel(liga) as string,
        clans: besetzt.filter((c) => c.liga === liga),
    }));
}

/** Höchstens ein Abzeichen auf der Tafel (DESIGN.md): der Clan mit der längsten Siegesserie, ab 10. */
export function serienClan(clans: Clan[]): Clan | null {
    let best: Clan | null = null;
    for (const c of clans) if ((c.serie ?? 0) >= 10 && (!best || (c.serie ?? 0) > (best.serie ?? 0))) best = c;
    return best;
}

// ---------------------------------------------------------------- Kalender
// Regeln wie website-neu/baue.py (Seite /events) und bisher FeaturesSection.svelte
// (Max, Orga-Chat 28.10.: „alles kommt jeden Monat wieder“). Bei Änderungen beide nachziehen.
export interface Termin {
    id: 'cwl' | '1v1' | 'perfect' | 'trophy' | 'spieleabend';
    name: string;
    unter: string;
    von: Date;
    bis: Date;
    woechentlich?: boolean;
}

const tag = (j: number, m: number, d: number) => new Date(j, m, d);
const plus = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
function letzterMontag(j: number, m: number): Date {
    const t = tag(j, m + 1, 0);
    return plus(t, -((t.getDay() + 6) % 7));
}
export function heute(): Date {
    const h = new Date();
    h.setHours(0, 0, 0, 0);
    return h;
}

export function kalender(h: Date = heute()): Termin[] {
    const j = h.getFullYear();
    const m = h.getMonth();
    const erster = tag(j, m, 1);
    let pdVon = letzterMontag(m === 0 ? j - 1 : j, m === 0 ? 11 : m - 1);
    let pdBis = plus(letzterMontag(j, m), -1);
    if (h > pdBis) {
        // ab dem letzten Montag läuft schon die nächste Saison
        pdVon = letzterMontag(j, m);
        pdBis = plus(letzterMontag(m === 11 ? j + 1 : j, m === 11 ? 0 : m + 1), -1);
    }
    const thVon = plus(erster, ((8 - erster.getDay()) % 7) + 14); // dritter Montag
    const sa = plus(h, (6 - h.getDay() + 7) % 7); // nächster Samstag, heute eingeschlossen
    // Nach dem 11. ist die CWL des Monats vorbei: dann die nächste zeigen statt „vorbei“.
    const cwl = h.getDate() > 11 ? tag(j, m + 1, 1) : erster;
    return [
        { id: 'cwl', name: 'CWL', unter: 'Clankriegsliga, alle Clans', von: cwl, bis: plus(cwl, 10) },
        { id: '1v1', name: '1v1-Event', unter: 'Monatliches Turnier', von: erster, bis: tag(j, m + 1, 0) },
        { id: 'perfect', name: 'Perfect Day Battle', unter: 'Legend-Liga 1', von: pdVon, bis: pdBis },
        { id: 'trophy', name: 'Trophy Hunt', unter: 'Legend-Liga 2', von: thVon, bis: plus(thVon, 6) },
        { id: 'spieleabend', name: 'Spieleabend', unter: 'Im Discord', von: sa, bis: sa, woechentlich: true },
    ];
}

export interface Stand {
    laeuft: boolean;
    vorbei: boolean;
    text: string;
}
const TAG_MS = 864e5;
const tageZwischen = (a: Date, b: Date) => Math.round((b.getTime() - a.getTime()) / TAG_MS);

export function stand(ev: Termin, h: Date = heute()): Stand {
    if (ev.von <= h && h <= ev.bis) {
        const rest = tageZwischen(h, ev.bis);
        const text = ev.woechentlich ? 'heute, 20 Uhr' : rest === 0 ? 'letzter Tag' : `noch ${rest} ${rest === 1 ? 'Tag' : 'Tage'}`;
        return { laeuft: true, vorbei: false, text };
    }
    const tage = tageZwischen(h, ev.von);
    if (tage > 0) return { laeuft: false, vorbei: false, text: tage === 1 ? 'morgen' : `in ${tage} Tagen` };
    return { laeuft: false, vorbei: true, text: 'vorbei' };
}

const ARTIKEL: Record<string, string> = {
    trophy: 'die Trophy Hunt',
    cwl: 'die CWL',
    '1v1': 'das 1v1-Event',
    perfect: 'das Perfect Day Battle',
};
const mitArtikel = (e: Termin) => ARTIKEL[e.id] ?? e.name;
const gross = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const aufzaehlen = (xs: string[]) => (xs.length < 2 ? xs.join('') : `${xs.slice(0, -1).join(', ')} und ${xs[xs.length - 1]}`);

/**
 * Der Tageseinstieg (aus Runde 1, Entwurf C): ein Satz, was heute los ist,
 * nur aus dem echten Kalender. Reihenfolge: was heute beginnt, was heute
 * endet, Spieleabend am Samstag, was läuft (das, was am ehesten endet),
 * sonst das Nächste.
 */
export function tageszeile(h: Date = heute()): string {
    const evs = kalender(h).map((e) => ({ e, st: stand(e, h) }));
    const termine = evs.filter((x) => !x.e.woechentlich);
    const beginnt = termine.filter((x) => +x.e.von === +h).map((x) => x.e);
    const laeuft = termine.filter((x) => x.st.laeuft && +x.e.von !== +h);
    const endet = laeuft.filter((x) => +x.e.bis === +h).map((x) => x.e);
    if (beginnt.length) return `Heute ${beginnt.length > 1 ? 'beginnen' : 'beginnt'} ${aufzaehlen(beginnt.map(mitArtikel))}.`;
    if (endet.length) return `Heute ist der letzte Tag für ${aufzaehlen(endet.map(mitArtikel))}.`;
    if (h.getDay() === 6) return 'Heute Abend ist Spieleabend im Discord, um 20 Uhr.';
    if (laeuft.length) {
        const x = [...laeuft].sort((a, b) => +a.e.bis - +b.e.bis)[0];
        return `${gross(mitArtikel(x.e))} läuft, ${x.st.text}.`;
    }
    const n = termine.filter((x) => x.e.von > h).sort((a, b) => +a.e.von - +b.e.von)[0];
    return n ? `Als Nächstes kommt ${mitArtikel(n.e)}, ${n.st.text}.` : 'Spieleabend ist am Samstag um 20 Uhr im Discord.';
}

// ---------------------------------------------------------------- Formate
const p2 = (n: number) => String(n).padStart(2, '0');
export const kurz = (d: Date) => `${p2(d.getDate())}.${p2(d.getMonth() + 1)}.`;
export const zahl = (n: number | null | undefined) => (n === null || n === undefined ? '–' : n.toLocaleString('de-DE'));
export const WOCHENTAG = ['Sonntag', 'Montag', 'Dienstag', 'Mittwoch', 'Donnerstag', 'Freitag', 'Samstag'];
export const MONAT = ['Januar', 'Februar', 'März', 'April', 'Mai', 'Juni', 'Juli', 'August', 'September', 'Oktober', 'November', 'Dezember'];
export const datumLang = (d: Date) => `${WOCHENTAG[d.getDay()]}, ${d.getDate()}. ${MONAT[d.getMonth()]}`;

/** Zeitraum für den Aushang */
export function zeitraum(ev: Termin): string {
    if (ev.woechentlich) return 'Samstag, 20 Uhr';
    return `${kurz(ev.von)} bis ${kurz(ev.bis)}`;
}

// ---------------------------------------------------------------- Laden
async function json(url: string): Promise<any> {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
    return r.json();
}

/** Mitglieder: was das Spiel sagt (Backend hängt `mitgliederImSpiel` an), sonst die Bot-Liste. */
function zahlImSpiel(c: any): number | null {
    const n = c?.mitgliederImSpiel;
    return typeof n === 'number' && Number.isFinite(n) && n >= 0 ? n : null;
}

/** Alle Clans aller drei Spiele, sortiert wie auf der Website, mit den Kerndaten der Detailabfrage. */
export async function ladeClans(api: string): Promise<SpielDaten[]> {
    const erg = await Promise.allSettled(
        SPIELE.map(async (sp) => {
            const aufnahmeAnfrage = sp.typ === 'coc' ? ladeAufnahme() : null;
            const liste: any[] = await json(`${api}/api/${sp.typ}/clans`);
            const sortiert = (Array.isArray(liste) ? liste : []).sort((a, b) => (a.index || 0) - (b.index || 0));
            const aufnahme = (await aufnahmeAnfrage) ?? {};
            const clans = await Promise.all(
                sortiert.map(async (c): Promise<Clan> => {
                    let d: any = {};
                    try {
                        d = await json(`${api}/api/${sp.typ}/clans/${encodeURIComponent(c.tag)}`);
                    } catch {
                        /* Liste reicht für den Wimpel */
                    }
                    let mitglieder = zahlImSpiel(c);
                    if (mitglieder === null && typeof d.members === 'number') mitglieder = d.members;
                    return {
                        typ: sp.typ,
                        name: c.nameDB || d.name || c.tag,
                        tag: c.tag,
                        wappen: wappen(c.badgeUrl || c.badgeUrls?.large || d.badgeUrls?.large, 200),
                        mitglieder,
                        kapazitaet: sp.kapazitaet,
                        frei: mitglieder === null ? null : Math.max(0, sp.kapazitaet - mitglieder),
                        aufnahme: aufnahme[c.tag] ?? null,
                        pokaleAb: d.requiredTrophies ?? null,
                        liga: sp.typ === 'coc' ? (d.warLeague?.name ?? null) : null,
                        serie: sp.typ === 'coc' ? (d.warWinStreak ?? null) : null,
                        pfad: `${sp.typ}/clan/${encodeURIComponent(String(c.tag).replace('#', ''))}`,
                    };
                }),
            );
            return { ...sp, clans, fehler: false };
        }),
    );
    return erg.map((e, i) => (e.status === 'fulfilled' ? e.value : { ...SPIELE[i], clans: [], fehler: true }));
}

export interface DiscordDaten {
    mitglieder: number | null;
    online: number | null;
    einladung: string | null;
}

/** Discord: Mitgliederzahl (Backend), „gerade da“ und die Einladung aus dem öffentlichen Widget. */
export async function ladeDiscord(api: string): Promise<DiscordDaten> {
    const [gilde, fam, bew] = await Promise.allSettled([
        json(`${api}/api/guild`),
        json(`https://discord.com/api/guilds/${FAMILY_ID}/widget.json`),
        json(`https://discord.com/api/guilds/${BEWERBUNG_ID}/widget.json`),
    ]);
    const wert = (p: PromiseSettledResult<any>) => (p.status === 'fulfilled' ? p.value : null);
    const n = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) ? x : null);
    const einladung = wert(bew)?.instant_invite;
    return {
        mitglieder: n(wert(gilde)?.membercount),
        online: n(wert(fam)?.presence_count),
        einladung: typeof einladung === 'string' && /^https:\/\/discord\.(com|gg)\//.test(einladung) ? einladung : null,
    };
}

export interface Platz {
    platz: number;
    name: string;
    formatiert: string;
}
export interface Rangliste {
    titel: string;
    eintraege: Platz[];
}

/** Die drei Ranglisten der Startseite (LostSMP), wie /ranglisten sie zeigt. Null, wenn nicht erreichbar. */
export async function ladeBestenliste(): Promise<Rangliste[] | null> {
    let r: any;
    try {
        r = await json('/ranglisten.json');
    } catch {
        return null;
    }
    return waehleRanglisten(r);
}

export const RANGLISTEN: [string, string][] = [
    ['spielzeit', 'Meiste Spielzeit'],
    ['bloecke_abgebaut', 'Meiste Blöcke abgebaut'],
    ['distanz_zu_fuss', 'Weiteste Strecke zu Fuß'],
];
export function waehleRanglisten(r: any): Rangliste[] | null {
    const l = r?.ranglisten;
    if (!l) return null;
    const aus = RANGLISTEN.filter(([k]) => Array.isArray(l[k]?.eintraege) && l[k].eintraege.length).map(([k, titel]) => ({
        titel,
        eintraege: l[k].eintraege.slice(0, 3).map((e: any) => ({
            platz: Number(e.platz),
            name: String(e.name ?? ''),
            formatiert: String(e.formatiert ?? ''),
        })),
    }));
    return aus.length ? aus : null;
}
