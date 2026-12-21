<script lang="ts">
    import Skelett from './Skelett.svelte';
    import { knopfArbeitet } from './knopf';
    // Roster-Listen und F2P-CWL-Aufstellung bearbeiten (seit 01.12.2026,
    // Wunsch der Vize). Die Seite entscheidet nichts: jede Aktion geht über
    // /api/coc/manage/… an den LOST Manager, der Recht und Regeln prüft wie
    // bei /roster und /f2pcwl (lostmanager/verwaltung/Aufstellung.java).
    //
    // Gleichzeitige Änderungen: jede Schreibaktion schickt den Stand mit, den
    // diese Seite gerade zeigt (`von`). Hat ihn inzwischen jemand anderes
    // geändert – im Discord oder in einem zweiten Browser –, antwortet der Bot
    // mit 409, die Seite sagt das und lädt neu. Nichts wird still überschrieben.
    import { onMount, onDestroy } from 'svelte';
    import { user, loading as authLaedt, login } from './auth';

    export let apiBaseUrl: string;

    type Reiter = 'f2p' | 'roster';
    let reiter: Reiter =
        new URLSearchParams(window.location.search).get('reiter') === 'roster'
            ? 'roster'
            : 'f2p';

    interface Antwort {
        ok: boolean;
        status: number;
        daten: any;
    }

    interface Meldung {
        art: 'ok' | 'fehler';
        text: string;
        hinweise: string[];
    }

    let meldung: Meldung | null = null;
    let meldungTimer: ReturnType<typeof setTimeout> | null = null;
    let beschaeftigt = false;
    let verweigert = false;

    /** Der Bot schreibt Namen discordtypisch in `Backticks`; hier werden daraus „Anführungszeichen“. */
    const lesbar = (t: string) => t.replace(/`([^`]*)`/g, '„$1“');

    function zeige(m: Meldung) {
        meldung = { ...m, text: lesbar(m.text), hinweise: m.hinweise.map(lesbar) };
        if (meldungTimer) clearTimeout(meldungTimer);
        // Fehler und Hinweise bleiben stehen, bis man sie wegklickt.
        if (m.art === 'ok' && m.hinweise.length === 0) {
            meldungTimer = setTimeout(() => (meldung = null), 5000);
        }
    }

    onDestroy(() => {
        if (meldungTimer) clearTimeout(meldungTimer);
    });

    async function frage(aktion: string, koerper: Record<string, unknown> = {}): Promise<Antwort> {
        try {
            const res = await fetch(`${apiBaseUrl}/api/coc/manage/${aktion}`, {
                method: 'POST',
                credentials: 'include',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(koerper),
            });
            let daten: any = null;
            try {
                daten = await res.json();
            } catch {
                // bleibt null
            }
            if (res.status === 403) verweigert = true;
            return { ok: res.ok, status: res.status, daten };
        } catch {
            return {
                ok: false,
                status: 0,
                daten: { error: 'Die Anfrage kam nicht durch – Verbindung prüfen und erneut versuchen.' },
            };
        }
    }

    function fehlertext(a: Antwort): string {
        if (a.status === 401) return 'Die Anmeldung ist abgelaufen – bitte neu anmelden.';
        if (a.status === 502) return 'Der LOST Manager ist gerade nicht erreichbar.';
        return a.daten?.error ?? `Fehlgeschlagen (${a.status})`;
    }

    /** Schreibaktion ausführen, Ergebnis melden, danach immer den echten Stand neu laden. */
    async function schreibe(aktion: string, koerper: Record<string, unknown>, neuLaden: () => Promise<void>) {
        if (beschaeftigt) return false;
        const fertig = knopfArbeitet();
        beschaeftigt = true;
        const a = await frage(aktion, koerper);
        if (a.ok) {
            zeige({ art: 'ok', text: a.daten?.meldung ?? 'Erledigt.', hinweise: a.daten?.hinweise ?? [] });
        } else {
            zeige({
                art: 'fehler',
                text: fehlertext(a) + (a.status === 409 ? ' Die Liste ist neu geladen.' : ''),
                hinweise: [],
            });
        }
        await neuLaden();
        beschaeftigt = false;
        await fertig(a.ok);
        return a.ok;
    }

    // ------------------------------------------------------------------
    // Spielersuche (für beide Reiter)
    // ------------------------------------------------------------------

    interface Treffer {
        tag: string;
        name: string;
        th: number;
        clan: string | null;
    }

    let suche = '';
    let treffer: Treffer[] = [];
    let gewaehlt: Treffer | null = null;
    let sucheTimer: ReturnType<typeof setTimeout> | null = null;
    let sucheLaeuft = false;

    function sucheGeaendert() {
        gewaehlt = null;
        if (sucheTimer) clearTimeout(sucheTimer);
        const q = suche.trim();
        if (q.length < 2) {
            treffer = [];
            return;
        }
        sucheTimer = setTimeout(async () => {
            sucheLaeuft = true;
            const a = await frage('spieler/suche', { q });
            sucheLaeuft = false;
            if (q !== suche.trim()) return; // inzwischen weitergetippt
            treffer = a.ok ? a.daten.spieler : [];
        }, 250);
    }

    function waehle(t: Treffer) {
        gewaehlt = t;
        treffer = [];
        suche = '';
    }

    function sucheZuruecksetzen() {
        gewaehlt = null;
        suche = '';
        treffer = [];
    }

    // ------------------------------------------------------------------
    // F2P-CWL
    // ------------------------------------------------------------------

    interface Team {
        teamNo: number;
        clanTag: string | null;
        clanName: string | null;
        sollGroesse: number;
        maxKader: number;
        minTh: number;
    }
    interface CwlSpieler {
        tag: string;
        name: string;
        team: number;
        herkunft: string;
        heimatclan: string | null;
        vorteam: number | null;
        th: number | null;
        verlinkt: boolean;
    }
    interface F2pStand {
        season: string;
        state: string;
        trockenlauf: boolean;
        bearbeitbar: boolean;
        saisons: { season: string; state: string }[];
        teams: Team[];
        spieler: CwlSpieler[];
    }

    let f2p: F2pStand | null = null;
    let f2pFehler: string | null = null;
    let f2pLaedt = false;
    let saison = '';
    let neuTeam = 1;
    let entfernenTag: string | null = null;
    let entfernenGrund = '';

    async function ladeF2p(s: string = saison) {
        f2pLaedt = true;
        const a = await frage('f2pcwl/uebersicht', s ? { season: s } : {});
        f2pLaedt = false;
        if (!a.ok) {
            f2pFehler = fehlertext(a);
            return;
        }
        f2pFehler = null;
        f2p = a.daten;
        saison = a.daten.season;
        if (f2p && !f2p.teams.some((t) => t.teamNo === neuTeam) && f2p.teams.length) {
            neuTeam = f2p.teams[0].teamNo;
        }
    }

    $: teamListen = f2p
        ? f2p.teams.map((t) => ({ team: t, spieler: f2p!.spieler.filter((s) => s.team === t.teamNo) }))
        : [];
    $: ohneTeam = f2p ? f2p.spieler.filter((s) => !f2p!.teams.some((t) => t.teamNo === s.team)) : [];
    $: schonDrin = gewaehlt && f2p ? f2p.spieler.find((s) => s.tag === gewaehlt!.tag) : undefined;

    function saisonText(st: string) {
        switch (st) {
            case 'ANMELDUNG':
                return 'Anmeldung';
            case 'PLANUNG':
                return 'Planung';
            case 'EINGETEILT':
                return 'eingeteilt';
            case 'WECHSEL':
                return 'Clanwechsel';
            case 'LAUFEND':
                return 'läuft';
            case 'ABGESCHLOSSEN':
                return 'abgeschlossen';
            default:
                return st;
        }
    }

    function merkmale(s: CwlSpieler): string {
        const m: string[] = [];
        if (s.th) m.push(`TH ${s.th}`);
        if (s.herkunft === 'GAST') m.push('Gast');
        if (s.vorteam) m.push(`vorher T${s.vorteam}`);
        if (!s.verlinkt) m.push('nicht verlinkt');
        return m.join(', ');
    }

    async function f2pVerschieben(s: CwlSpieler, nach: number) {
        if (nach === s.team) return;
        await schreibe('f2pcwl/verschieben', { season: saison, tag: s.tag, von: s.team, nach }, () => ladeF2p());
    }

    async function f2pEntfernen(s: CwlSpieler) {
        const ok = await schreibe(
            'f2pcwl/entfernen',
            { season: saison, tag: s.tag, von: s.team, grund: entfernenGrund },
            () => ladeF2p(),
        );
        if (ok) {
            entfernenTag = null;
            entfernenGrund = '';
        }
    }

    async function f2pHinzufuegen() {
        if (!gewaehlt) return;
        const ok = await schreibe(
            'f2pcwl/hinzufuegen',
            { season: saison, tag: gewaehlt.tag, team: neuTeam },
            () => ladeF2p(),
        );
        if (ok) sucheZuruecksetzen();
    }

    // ------------------------------------------------------------------
    // Roster
    // ------------------------------------------------------------------

    interface RosterKurz {
        name: string;
        minTh: number;
        geschlossen: boolean;
        nurAbmelden: boolean;
        dabei: number;
        abgemeldet: number;
        clans: { tag: string; name: string }[];
    }
    interface Teilnehmer {
        tag: string;
        name: string;
        status: 'signup' | 'signoff';
        th: number;
        clan: string | null;
    }

    let rosters: RosterKurz[] = [];
    let rosterName = '';
    let rosterInfo: RosterKurz | null = null;
    let teilnehmer: Teilnehmer[] = [];
    let rosterFehler: string | null = null;
    let rosterLaedt = false;
    let offen: string | null = null; // aufgeklappte Zeile
    let zielRoster = '';
    let neuStatus: 'signup' | 'signoff' = 'signup';

    async function ladeRosterListe() {
        const a = await frage('roster/uebersicht');
        if (!a.ok) {
            rosterFehler = fehlertext(a);
            return;
        }
        rosters = a.daten.rosters;
        if (!rosterName || !rosters.some((r) => r.name === rosterName)) {
            // Vorauswahl: der offene Roster mit den meisten Einträgen.
            const offene = rosters.filter((r) => !r.geschlossen);
            const vorschlag = (offene.length ? offene : rosters)
                .slice()
                .sort((x, y) => y.dabei + y.abgemeldet - (x.dabei + x.abgemeldet))[0];
            rosterName = vorschlag?.name ?? '';
        }
    }

    async function ladeRoster() {
        if (!rosterName) return;
        rosterLaedt = true;
        const [u, l] = await Promise.all([frage('roster/uebersicht'), frage('roster/liste', { name: rosterName })]);
        rosterLaedt = false;
        if (u.ok) rosters = u.daten.rosters;
        if (!l.ok) {
            rosterFehler = fehlertext(l);
            teilnehmer = [];
            rosterInfo = null;
            return;
        }
        rosterFehler = null;
        rosterInfo = { ...l.daten.roster, dabei: 0, abgemeldet: 0 };
        teilnehmer = l.daten.teilnehmer;
    }

    async function rosterStart() {
        rosterLaedt = true;
        await ladeRosterListe();
        await ladeRoster();
    }

    $: dabei = teilnehmer.filter((t) => t.status === 'signup');
    $: abgemeldet = teilnehmer.filter((t) => t.status === 'signoff');
    $: andereRoster = rosters.filter((r) => r.name !== rosterName && !r.geschlossen);
    $: imRoster = gewaehlt ? teilnehmer.find((t) => t.tag === gewaehlt!.tag) : undefined;

    function aufklappen(t: Teilnehmer) {
        offen = offen === t.tag ? null : t.tag;
        zielRoster = andereRoster[0]?.name ?? '';
    }

    async function rosterStatus(t: Teilnehmer) {
        const nach = t.status === 'signup' ? 'signoff' : 'signup';
        // Die Zeile wandert in die andere Liste; dort soll sie nicht aufgeklappt auftauchen.
        if (await schreibe('roster/status', { name: rosterName, tag: t.tag, von: t.status, nach }, ladeRoster)) {
            offen = null;
        }
    }

    async function rosterEntfernen(t: Teilnehmer) {
        if (await schreibe('roster/entfernen', { name: rosterName, tag: t.tag, von: t.status }, ladeRoster)) {
            offen = null;
        }
    }

    async function rosterVerschieben(t: Teilnehmer) {
        if (!zielRoster) return;
        const ziel = zielRoster;
        if (await schreibe('roster/verschieben', { name: rosterName, tag: t.tag, von: t.status, ziel }, ladeRoster)) {
            offen = null;
        }
    }

    async function rosterEintragen() {
        if (!gewaehlt) return;
        if (
            await schreibe(
                'roster/eintragen',
                { name: rosterName, tag: gewaehlt.tag, status: neuStatus },
                ladeRoster,
            )
        ) {
            sucheZuruecksetzen();
        }
    }

    function clanSatz(r: RosterKurz | null): string {
        if (!r || !r.clans?.length) return '';
        const namen = r.clans.map((c) => c.name);
        return namen.length === 1
            ? `Läuft über ${namen[0]}.`
            : `Läuft über ${namen.slice(0, -1).join(', ')} und ${namen[namen.length - 1]}.`;
    }

    // ------------------------------------------------------------------

    function wechsle(r: Reiter) {
        if (r === reiter) return;
        reiter = r;
        sucheZuruecksetzen();
        meldung = null;
        const url = new URL(window.location.href);
        if (r === 'roster') url.searchParams.set('reiter', 'roster');
        else url.searchParams.delete('reiter');
        window.history.replaceState({}, '', url);
        if (r === 'roster' && !rosters.length) rosterStart();
        if (r === 'f2p' && !f2p) ladeF2p();
    }

    let gestartet = false;
    $: if (!gestartet && !$authLaedt && $user) {
        gestartet = true;
        if (reiter === 'f2p') ladeF2p();
        else rosterStart();
    }

    onMount(() => {
        const esc = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                entfernenTag = null;
                offen = null;
            }
        };
        addEventListener('keydown', esc);
        return () => removeEventListener('keydown', esc);
    });
</script>

<div class="hm-seite aufstellung">
    <header class="hm-kopf af-kopf">
        <h1 class="hm-titel mittel">Aufstellung</h1>
        <p class="hm-satz">
            F2P-CWL-Teams und Roster-Listen bearbeiten. Es gilt derselbe Stand wie bei <span class="af-befehl">/f2pcwl</span> und
            <span class="af-befehl">/roster</span> im Discord.
        </p>
    </header>

    {#if $authLaedt}
        <div class="af-sk"><Skelett anzahl={4} rund={false} titel="Wird geladen" /></div>
    {:else if !$user}
        <section class="leer">
            <p>Diese Seite ist für Vize, Anführer und Admins. Bitte erst mit Discord anmelden.</p>
            <button type="button" class="knopf" on:click={login}>Mit Discord anmelden</button>
        </section>
    {:else if verweigert}
        <section class="leer">
            <p>
                Das dürfen nur Vize, Anführer und Admins eines LOST-Clans in Clash of Clans – dieselbe Regel wie bei
                /roster und /f2pcwl im Discord.
            </p>
        </section>
    {:else}
        <nav class="hm-reiter af-reiter" aria-label="Bereich">
            <button type="button" class:aktiv={reiter === 'f2p'} aria-pressed={reiter === 'f2p'} on:click={() => wechsle('f2p')}
                >F2P-CWL</button
            >
            <button
                type="button"
                class:aktiv={reiter === 'roster'}
                aria-pressed={reiter === 'roster'}
                on:click={() => wechsle('roster')}>Roster</button
            >
        </nav>

        {#if reiter === 'f2p'}
            <section class="inhalt" aria-busy={f2pLaedt}>
                {#if f2pFehler}
                    <p class="fehler" role="alert">{f2pFehler}</p>
                {/if}
                {#if f2p}
                    <div class="kopfzeile">
                        <label class="af-feld schmal">
                            <span class="label">Saison</span>
                            <select bind:value={saison} on:change={() => ladeF2p(saison)} disabled={beschaeftigt}>
                                {#each f2p.saisons as s (s.season)}
                                    <option value={s.season}>{s.season} – {saisonText(s.state)}</option>
                                {/each}
                            </select>
                        </label>
                        <p class="stand">
                            {#if !f2p.bearbeitbar}
                                Diese Saison ist abgeschlossen und lässt sich nur ansehen.
                            {:else if f2p.trockenlauf}
                                Trockenlauf: Der Bot schreibt mit und postet nichts.
                            {:else}
                                Die Saison ist scharf. Teamrollen auf Discord gleicht der Bot erst mit
                                <span class="af-befehl">/f2pcwl uebernehmen</span> an, die Website setzt keine Rollen.
                            {/if}
                        </p>
                    </div>

                    {#if f2p.bearbeitbar}
                        <div class="hinzu">
                            <h2>Spieler eintragen</h2>
                            {@render suchfeld()}
                            {#if gewaehlt}
                                <div class="reihe">
                                    <label class="af-feld schmal">
                                        <span class="label">In Team</span>
                                        <select bind:value={neuTeam}>
                                            {#each f2p.teams as t (t.teamNo)}
                                                <option value={t.teamNo}>Team {t.teamNo}{t.clanName ? ` – ${t.clanName}` : ''}</option>
                                            {/each}
                                        </select>
                                    </label>
                                    <button
                                        type="button"
                                        class="knopf klein"
                                        on:click={f2pHinzufuegen}
                                        disabled={beschaeftigt || !!schonDrin}>Eintragen</button
                                    >
                                </div>
                                {#if schonDrin}
                                    <p class="unter">{gewaehlt.name} steht schon in Team {schonDrin.team}. Verschieben geht direkt in der Liste.</p>
                                {/if}
                            {/if}
                        </div>
                    {/if}

                    <div class="teams">
                        {#each teamListen as { team, spieler } (team.teamNo)}
                            {@const voll = team.maxKader > 0 && spieler.length > team.maxKader}
                            <section class="team" aria-labelledby="team-{team.teamNo}">
                                <header class="team-kopf">
                                    <div>
                                        <h2 id="team-{team.teamNo}">Team {team.teamNo}</h2>
                                        {#if team.clanName}<span class="unter">{team.clanName}</span>{/if}
                                    </div>
                                    <div class="groesse" class:zu-viel={voll}>
                                        <b>{spieler.length}</b>{' '}<span>
                                            {#if team.maxKader > 0}von {team.maxKader} im Kader{#if voll}, {spieler.length - team.maxKader} zu viel{/if}{:else}kein Kader festgelegt{/if}
                                        </span>
                                    </div>
                                </header>
                                {#if spieler.length === 0}
                                    <p class="af-hinweis">Noch niemand eingeteilt.</p>
                                {:else}
                                    <ul class="af-liste">
                                        {#each spieler as s (s.tag)}
                                            {@render cwlZeile(s)}
                                        {/each}
                                    </ul>
                                {/if}
                            </section>
                        {/each}
                        {#if ohneTeam.length}
                            <section class="team">
                                <header class="team-kopf"><h2>Ohne konfiguriertes Team</h2></header>
                                <ul class="af-liste">
                                    {#each ohneTeam as s (s.tag)}
                                        {@render cwlZeile(s)}
                                    {/each}
                                </ul>
                            </section>
                        {/if}
                    </div>
                {:else if f2pLaedt}
                    <Skelett anzahl={6} rund={false} titel="Aufstellung wird geladen" />
                {/if}
            </section>
        {:else}
            <section class="inhalt" aria-busy={rosterLaedt}>
                {#if rosterFehler}
                    <p class="fehler" role="alert">{rosterFehler}</p>
                {/if}
                {#if rosters.length}
                    <div class="kopfzeile">
                        <label class="af-feld breit">
                            <span class="label">Roster</span>
                            <select bind:value={rosterName} on:change={() => { offen = null; ladeRoster(); }} disabled={beschaeftigt}>
                                {#each rosters as r (r.name)}
                                    <option value={r.name}
                                        >{r.name} ({r.dabei} dabei, {r.abgemeldet} abgemeldet){r.geschlossen ? ' – geschlossen' : ''}</option
                                    >
                                {/each}
                            </select>
                        </label>
                        {#if rosterInfo}
                            <p class="stand">
                                {clanSatz(rosterInfo)} Mindestens Rathaus {rosterInfo.minTh}.
                                {#if rosterInfo.geschlossen}Der Roster ist geschlossen und lässt sich nicht mehr ändern.{/if}
                            </p>
                        {/if}
                    </div>

                    {#if rosterInfo && !rosterInfo.geschlossen}
                        <div class="hinzu">
                            <h2>Spieler eintragen</h2>
                            {@render suchfeld()}
                            {#if gewaehlt}
                                <div class="reihe">
                                    <div class="umschalter" role="radiogroup" aria-label="Status">
                                        <button type="button" role="radio" aria-checked={neuStatus === 'signup'} class:aktiv={neuStatus === 'signup'} on:click={() => (neuStatus = 'signup')}>{#if neuStatus === 'signup'}<svg class="haken" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}Dabei</button>
                                        <button type="button" role="radio" aria-checked={neuStatus === 'signoff'} class:aktiv={neuStatus === 'signoff'} on:click={() => (neuStatus = 'signoff')}>{#if neuStatus === 'signoff'}<svg class="haken" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}Abgemeldet</button>
                                    </div>
                                    <button type="button" class="knopf klein" on:click={rosterEintragen} disabled={beschaeftigt || !!imRoster}
                                        >Eintragen</button
                                    >
                                </div>
                                {#if imRoster}
                                    <p class="unter">
                                        {gewaehlt.name} steht schon im Roster ({imRoster.status === 'signup' ? 'dabei' : 'abgemeldet'}).
                                    </p>
                                {:else if neuStatus === 'signup' && rosterInfo && gewaehlt.th < rosterInfo.minTh}
                                    <p class="unter">Rathaus {gewaehlt.th} liegt unter dem Minimum von {rosterInfo.minTh} – der Bot lehnt das Anmelden ab.</p>
                                {/if}
                            {/if}
                        </div>
                    {/if}

                    <div class="spalten">
                        {@render rosterListe('Dabei', dabei)}
                        {@render rosterListe('Abgemeldet', abgemeldet)}
                    </div>
                {:else if rosterLaedt}
                    <Skelett anzahl={6} rund={false} titel="Roster werden geladen" />
                {:else if !rosterFehler}
                    <p class="af-hinweis">Es gibt gerade keinen Roster.</p>
                {/if}
            </section>
        {/if}
    {/if}

    {#if meldung}
        <div class="meldung" class:fehlschlag={meldung.art === 'fehler'} role={meldung.art === 'fehler' ? 'alert' : 'status'}>
            <div>
                <p>{meldung.text}</p>
                {#each meldung.hinweise as h}
                    <p class="unter">{h}</p>
                {/each}
            </div>
            <button type="button" class="schliessen" aria-label="Meldung schließen" on:click={() => (meldung = null)}>
                <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
            </button>
        </div>
    {/if}
</div>

{#snippet suchfeld()}
    {#if gewaehlt}
        <div class="gewaehlt">
            <span><b>{gewaehlt.name}</b> <span class="mono leise">{gewaehlt.tag}</span></span>
            <span class="unter">Rathaus {gewaehlt.th}{gewaehlt.clan ? `, ${gewaehlt.clan}` : ', in keinem LOST-Clan'}</span>
            <button type="button" class="textlink" on:click={sucheZuruecksetzen}>Anderen wählen</button>
        </div>
    {:else}
        <label class="af-feld">
            <span class="label">Name oder Tag</span>
            <input
                type="text"
                bind:value={suche}
                on:input={sucheGeaendert}
                placeholder="z. B. Anna oder #2PQ…"
                autocomplete="off"
                spellcheck="false"
            />
        </label>
        {#if sucheLaeuft}
            <p class="unter">Sucht …</p>
        {:else if suche.trim().length >= 2 && treffer.length === 0}
            <p class="unter">Kein verlinkter Spieler gefunden.</p>
        {/if}
        {#if treffer.length}
            <ul class="treffer">
                {#each treffer as t (t.tag)}
                    <li>
                        <button type="button" on:click={() => waehle(t)}>
                            <span><b>{t.name}</b> <span class="mono leise">{t.tag}</span></span>
                            <span class="unter">TH {t.th}{t.clan ? `, ${t.clan}` : ''}</span>
                        </button>
                    </li>
                {/each}
            </ul>
        {/if}
    {/if}
{/snippet}

{#snippet cwlZeile(s: CwlSpieler)}
    <li class="zeile-cwl">
        <div class="wer">
            <span class="name">{s.name}</span>
            <span class="unter"><span class="mono">{s.tag}</span> {merkmale(s)}</span>
        </div>
        {#if f2p?.bearbeitbar}
            <label class="team-wahl">
                <span class="sr">Team für {s.name}</span>
                <select
                    value={s.team}
                    disabled={beschaeftigt}
                    on:change={(e) => {
                        // Die Auswahl zeigt bis zur Antwort den alten Stand; das neue Team
                        // erscheint erst, wenn der Bot es bestätigt und die Liste neu lädt.
                        const nach = Number(e.currentTarget.value);
                        e.currentTarget.value = String(s.team);
                        f2pVerschieben(s, nach);
                    }}
                >
                    {#each f2p.teams as t (t.teamNo)}
                        <option value={t.teamNo}>T{t.teamNo}</option>
                    {/each}
                </select>
            </label>
            <button
                type="button"
                class="weg"
                aria-label="{s.name} entfernen"
                aria-expanded={entfernenTag === s.tag}
                on:click={() => {
                    entfernenTag = entfernenTag === s.tag ? null : s.tag;
                    entfernenGrund = '';
                }}
            >
                <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
            </button>
        {/if}
        {#if entfernenTag === s.tag}
            <div class="bestaetigen">
                <label class="af-feld">
                    <span class="label">Grund (wer wollte es, warum)</span>
                    <input type="text" bind:value={entfernenGrund} maxlength="300" />
                </label>
                <div class="reihe">
                    <button type="button" class="knopf zweit klein gefahr" disabled={beschaeftigt} on:click={() => f2pEntfernen(s)}
                        >Aus der Aufstellung nehmen</button
                    >
                    <button type="button" class="textlink" on:click={() => (entfernenTag = null)}>Abbrechen</button>
                </div>
            </div>
        {/if}
    </li>
{/snippet}

{#snippet rosterListe(titel: string, liste: Teilnehmer[])}
    <section class="roster-spalte">
        <header class="team-kopf">
            <h2>{titel}</h2>
            <div class="groesse"><b>{liste.length}</b></div>
        </header>
        {#if liste.length === 0}
            <p class="af-hinweis">{titel === 'Dabei' ? 'Noch niemand angemeldet.' : 'Niemand abgemeldet.'}</p>
        {:else}
            <ul class="af-liste">
                {#each liste as t (t.tag)}
                    <li class="zeile-roster" class:auf={offen === t.tag}>
                        <button
                            type="button"
                            class="wer klappe"
                            aria-expanded={offen === t.tag}
                            disabled={!rosterInfo || rosterInfo.geschlossen}
                            on:click={() => aufklappen(t)}
                        >
                            <span class="name">{t.name}</span>
                            <span class="unter"><span class="mono">{t.tag}</span> TH {t.th}{t.clan ? `, ${t.clan}` : ''}</span>
                        </button>
                        {#if offen === t.tag}
                            <div class="aktionen">
                                <button type="button" class="knopf zweit klein" disabled={beschaeftigt} on:click={() => rosterStatus(t)}>
                                    {t.status === 'signup' ? 'Abmelden' : 'Anmelden'}
                                </button>
                                {#if andereRoster.length}
                                    <div class="reihe">
                                        <label class="af-feld schmal">
                                            <span class="sr">Ziel-Roster</span>
                                            <select bind:value={zielRoster}>
                                                {#each andereRoster as r (r.name)}
                                                    <option value={r.name}>{r.name}</option>
                                                {/each}
                                            </select>
                                        </label>
                                        <button type="button" class="knopf zweit klein" disabled={beschaeftigt || !zielRoster} on:click={() => rosterVerschieben(t)}
                                            >Verschieben</button
                                        >
                                    </div>
                                {/if}
                                <button type="button" class="knopf zweit klein gefahr" disabled={beschaeftigt} on:click={() => rosterEntfernen(t)}
                                    >Aus dem Roster nehmen</button
                                >
                            </div>
                        {/if}
                    </li>
                {/each}
            </ul>
        {/if}
    </section>
{/snippet}

<style>
    /* Arbeitsfläche im Vereinsheim (Lauf vereinsheim-rest/cwl, 21.12.2026): dieselben Farben, Schrift und Kanten
       wie die Tafeln, aber ruhig – keine Tafel, kein Papier, kaum Bewegung, Listen bleiben dicht. Nur der Block
       „Spieler eintragen“ (die eine Hauptaktion) liegt auf einem Brett. */
    .af-kopf {
        padding-bottom: 32px;
    }
    .af-befehl {
        font-weight: 700;
        color: var(--text);
        white-space: nowrap;
    }
    .af-reiter {
        margin-bottom: 0;
    }
    .af-sk {
        padding-top: 32px;
    }
    .leer {
        padding-top: 48px;
        padding-bottom: 96px;
        max-width: 720px;
    }
    .leer p {
        color: var(--leise);
        font-size: var(--t-l);
        margin-bottom: 24px;
        max-width: 52ch;
    }
    .inhalt {
        padding-top: 32px;
        padding-bottom: 96px;
    }
    .kopfzeile {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-end;
        gap: 16px 32px;
        margin-bottom: 32px;
    }
    .stand {
        flex: 1;
        min-width: 260px;
        color: var(--leise);
        font-size: var(--h-s);
        max-width: 64ch;
        padding-bottom: 10px;
        text-wrap: pretty;
    }
    .af-feld {
        display: flex;
        flex-direction: column;
        gap: 6px;
        min-width: 0;
    }
    .af-feld.schmal {
        min-width: 180px;
    }
    .af-feld.breit {
        min-width: min(100%, 360px);
    }
    .label {
        color: var(--leise);
        font-size: var(--h-s);
    }
    select,
    input[type='text'] {
        min-height: 44px;
        padding: 8px 12px;
        border-radius: var(--radius);
        border: 0;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        background: var(--fl);
        color: var(--text);
        font: inherit;
        font-size: 1rem;
        width: 100%;
        box-sizing: border-box;
    }
    select option {
        background: var(--fl);
        color: var(--text);
    }
    select:hover:not(:disabled),
    input[type='text']:hover {
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.6);
    }
    select:focus-visible,
    input[type='text']:focus-visible {
        outline: 2px solid var(--akzent);
        outline-offset: 2px;
    }
    select:disabled {
        opacity: 0.6;
    }
    /* Die eine Hauptaktion auf einem ruhigen Brett (Holz mit Haarlinie, keine Rahmenleiste) */
    .hinzu {
        background: var(--fl);
        border-radius: var(--radius);
        box-shadow: inset 0 0 0 1px var(--linie);
        padding: 20px 24px 24px;
        margin-bottom: 48px;
        max-width: 640px;
    }
    .hinzu h2 {
        font-size: var(--h-m);
        font-weight: 700;
        margin-bottom: 12px;
    }
    .hinzu input[type='text'],
    .hinzu select {
        background: var(--bg);
    }
    .reihe {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-end;
        gap: 12px 16px;
        margin-top: 12px;
    }
    .treffer {
        list-style: none;
        margin: 8px 0 0;
        padding: 0;
        border-top: 1px solid var(--linie);
    }
    .treffer button {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 2px;
        width: 100%;
        min-height: 48px;
        padding: 8px 12px;
        text-align: left;
        border-bottom: 1px solid var(--linie);
        border-radius: 0;
        transition: background var(--t-fast) var(--ease);
    }
    .treffer button:hover {
        background: rgb(242 233 216 / 0.05);
    }
    .gewaehlt {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px 16px;
    }
    .gewaehlt > span:first-child {
        font-size: var(--t-l);
    }
    .umschalter {
        display: inline-flex;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        padding: 2px;
    }
    .umschalter button {
        min-height: 40px;
        padding: 0 16px;
        border-radius: 999px;
        color: var(--leise);
    }
    /* Gewähltes auch ohne Farbe erkennbar: Fläche + Rahmen + Haken (DESIGN.md Bedien-Regeln) */
    .umschalter button {
        display: inline-flex;
        align-items: center;
        gap: 6px;
    }
    .umschalter button.aktiv {
        background: rgb(242 233 216 / 0.1);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.55);
        color: var(--text);
        font-weight: 700;
    }
    .haken {
        width: 14px;
        height: 14px;
        flex: none;
    }

    .teams {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
        gap: 48px 48px;
    }
    .spalten {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
        gap: 48px;
    }
    .team-kopf {
        display: flex;
        justify-content: space-between;
        align-items: flex-end;
        gap: 16px;
        padding-bottom: 12px;
        border-bottom: 1px solid var(--gold-linie);
    }
    .team-kopf h2 {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
    }
    .team-kopf .unter {
        display: block;
        margin-top: 4px;
    }
    .groesse {
        text-align: right;
    }
    /* Zahl fett mit gleich breiten Ziffern in einer Zeile mit „von 17 im Kader“ (höchstens drei Schriftgrößen je
       Bildschirm); „zu viel“ steht in Worten, nicht nur in Farbe */
    .groesse b {
        font-weight: 700;
        font-size: var(--h-m);
        line-height: 1.2;
        font-variant-numeric: tabular-nums;
        color: var(--text);
    }
    .groesse span {
        font-size: var(--h-s);
        color: var(--leise);
    }
    .groesse.zu-viel b,
    .groesse.zu-viel span {
        color: var(--af-warn);
    }
    .aufstellung {
        --af-warn: #f0a890;
        --af-warn-linie: #d9826b;
        padding-bottom: 32px;
    }
    .af-liste {
        list-style: none;
        margin: 0;
        padding: 0;
    }
    .af-hinweis {
        color: var(--leise);
        font-size: var(--h-s);
        padding: 12px 0;
    }
    .zeile-cwl {
        display: grid;
        grid-template-columns: minmax(0, 1fr) 84px 44px;
        gap: 8px 12px;
        align-items: center;
        padding: 8px 0;
        border-bottom: 1px solid var(--linie);
    }
    .wer {
        display: flex;
        flex-direction: column;
        min-width: 0;
        gap: 2px;
    }
    .name {
        font-size: var(--h-s);
        font-weight: 700;
        overflow-wrap: anywhere;
    }
    .wer .unter {
        font-size: var(--h-s);
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .wer .unter .mono,
    .gewaehlt .mono,
    .treffer .mono {
        font-size: 0.8125rem;
    }
    .team-wahl select {
        padding: 6px 10px;
        font-size: var(--h-s);
    }
    .weg,
    .schliessen {
        width: 44px;
        height: 44px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        border-radius: 999px;
        color: var(--leise);
        transition: color var(--t-fast) var(--ease), background var(--t-fast) var(--ease);
    }
    .weg:hover,
    .schliessen:hover {
        color: var(--text);
        background: rgb(242 233 216 / 0.07);
    }
    .bestaetigen {
        grid-column: 1 / -1;
        padding: 8px 0 12px;
    }
    .gefahr {
        color: var(--af-warn);
        box-shadow: inset 0 0 0 1px var(--af-warn-linie);
    }
    .gefahr:hover:not(:disabled) {
        background: rgb(217 130 107 / 0.12);
        box-shadow: inset 0 0 0 1px var(--af-warn);
    }
    .zeile-roster {
        border-bottom: 1px solid var(--linie);
    }
    .klappe {
        width: 100%;
        min-height: 56px;
        padding: 8px 12px;
        margin: 0 -12px;
        width: calc(100% + 24px);
        text-align: left;
        border-radius: var(--radius);
        transition: background var(--t-fast) var(--ease);
    }
    .klappe:hover:not(:disabled) {
        background: rgb(242 233 216 / 0.05);
    }
    .zeile-roster.auf .klappe {
        background: rgb(242 233 216 / 0.05);
    }
    .klappe:disabled {
        cursor: default;
    }
    .aktionen {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-end;
        gap: 12px 16px;
        padding: 4px 0 16px;
    }
    .aktionen .reihe {
        margin-top: 0;
    }

    .meldung {
        position: fixed;
        left: 50%;
        bottom: 24px;
        transform: translateX(-50%);
        width: min(560px, calc(100vw - 32px));
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 12px;
        padding: 12px 8px 12px 16px;
        border-radius: var(--radius);
        background: var(--holz-tafel);
        box-shadow:
            inset 0 0 0 1px var(--gold-linie),
            0 8px 24px rgb(10 7 4 / 0.45);
        color: var(--text);
        z-index: 30;
    }
    .meldung p {
        font-size: var(--h-s);
    }
    .meldung p + p {
        margin-top: 6px;
    }
    .meldung.fehlschlag {
        box-shadow:
            inset 0 0 0 1px var(--af-warn-linie),
            0 8px 24px rgb(10 7 4 / 0.45);
    }
    .meldung.fehlschlag > div > p:first-child {
        color: var(--af-warn);
    }
    .sr {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip: rect(0 0 0 0);
        white-space: nowrap;
    }
    @media (max-width: 640px) {
        .teams,
        .spalten {
            grid-template-columns: minmax(0, 1fr);
        }
        .zeile-cwl {
            grid-template-columns: minmax(0, 1fr) 76px 44px;
        }
        .kopfzeile .af-feld {
            width: 100%;
        }
        .hinzu {
            padding: 16px 16px 20px;
        }
    }
</style>
