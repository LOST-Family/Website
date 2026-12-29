<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { zahlImSpiel, zahlAusBotliste } from './mitgliederzahl';
    import ClanDetailPage from './ClanDetailPage.svelte';
    import CRClanDetailPage from './CRClanDetailPage.svelte';
    import BSClubDetailPage from './BSClubDetailPage.svelte';
    import { getApiPrefix, type GameType } from './auth';
    import { getClanBadgeUrl, wappenKlein } from './clanDisplay';
    import ClansWand, { type WandClan } from './heim/clans-wand.svelte';
    import { PLAETZE, bedingungWort, clanGruppen, wandSatz } from './heim/clans-daten';
    import { ladeAufnahme } from './heim/aufnahme';
    import { vorrat as ausVorrat, merke } from './vorrat';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string | null = null;
    export let gameType: GameType = 'coc';
    export let backPath: string = `/${gameType}/clans`;

    const dispatch = createEventDispatcher<{ navigate: string }>();

    interface Clan {
        tag: string;
        nameDB: string;
        index: number;
        mitgliederImSpiel?: number;
        badgeUrl: string;
    }

    // Zuletzt geladene Liste je Spiel, für die Dauer der Sitzung: Wer zwischen den Reitern
    // wechselt oder aus einem Clan zurückkommt, sieht die Liste sofort; im Hintergrund
    // wird trotzdem frisch geladen (Lauf ui-gefuehl, 21.12.2026).

    let allClans: Clan[] = [];
    let loading = true;
    let error: string | null = null;

    $: apiPrefix = getApiPrefix(gameType);

    $: filteredClans = clanTag
        ? allClans.filter((c) => c.tag === clanTag)
        : allClans;

    const MAX = PLAETZE;
    const REITER: { spiel: GameType; name: string }[] = [
        { spiel: 'coc', name: 'Clash of Clans' },
        { spiel: 'cr', name: 'Clash Royale' },
        { spiel: 'bs', name: 'Brawl Stars' },
    ];
    // Mitgliederzahl je Clan-Tag, kommt nach der Liste nach
    let counts: Record<string, number> = {};
    // Bedingung je Clan-Tag: CoC aus der Discord-Übersicht (heim/aufnahme.ts), CR/BS die
    // Trophäen aus der Detailabfrage, die auch die Startseite benutzt; kommt nach der Liste, der Platz auf dem Wimpel ist reserviert.
    let bedingungen: Record<string, string> = {};

    function go(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)
            return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }

    async function loadCounts(list: Clan[], prefix: string) {
        // Zahl aus dem Spiel (Backend hängt sie an die Liste); nur wo sie fehlt,
        // auf die Bot-Liste zurückfallen (siehe mitgliederzahl.ts). Bekannte Zahlen
        // aus dem Vorrat bleiben stehen, bis die neue da ist (kein Flackern).
        const neu: Record<string, number> = {};
        for (const c of list) {
            const n = zahlImSpiel(c);
            if (n !== null) neu[c.tag] = n;
        }
        counts = { ...counts, ...neu };
        merke(`zahlen${prefix}`, counts);
        await Promise.all(
            list
                .filter((c) => !(c.tag in counts))
                .map(async (c) => {
                    try {
                        const res = await fetch(
                            `${apiBaseUrl}${prefix}/clans/${encodeURIComponent(c.tag)}/members-lite`,
                        );
                        if (!res.ok) return;
                        const n = zahlAusBotliste(await res.json());
                        if (n === null) return;
                        counts[c.tag] = n;
                        counts = counts;
                        merke(`zahlen${prefix}`, counts);
                    } catch {
                        /* Zahl bleibt einfach weg */
                    }
                }),
        );
    }

    async function loadBedingungen(list: Clan[], prefix: string, spiel: GameType) {
        if (spiel === 'coc') {
            const aufnahme = await ladeAufnahme();
            if (prefix !== apiPrefix) return;
            // Ohne Eintrag bleibt die Zeile leer – der Wert aus dem Spiel wäre falsch.
            bedingungen = Object.fromEntries(list.map((c) => [c.tag, aufnahme[c.tag] ?? '']));
            merke(`bedingung${prefix}`, bedingungen);
            return;
        }
        await Promise.all(
            list.map(async (c) => {
                let wort = '';
                try {
                    const res = await fetch(`${apiBaseUrl}${prefix}/clans/${encodeURIComponent(c.tag)}`);
                    if (res.ok) {
                        const d = await res.json();
                        wort = bedingungWort(d?.requiredTrophies);
                    }
                } catch {
                    /* ohne Antwort bleibt die Zeile leer */
                }
                if (prefix !== apiPrefix) return;
                bedingungen = { ...bedingungen, [c.tag]: wort };
                merke(`bedingung${prefix}`, bedingungen);
            }),
        );
    }

    $: wort = gameType === 'bs' ? 'Clubs' : 'Clans';
    $: spielName = REITER.find((r) => r.spiel === gameType)?.name ?? '';
    $: gruppen = clanGruppen(filteredClans, gameType);
    $: zahlen = filteredClans.filter((c) => c.tag in counts).map((c) => counts[c.tag]);
    $: satz = wandSatz(filteredClans.length, wort, zahlen, MAX[gameType]);
    // Form des Ladezustands: wie zuletzt gesehen, sonst wie heute (CoC 2 F2P, 1 Extra, 6 normale)
    $: erwartet = gameType === 'coc' ? [2, 1, 6] : gameType === 'bs' ? [4] : [3];

    function wandClans(liste: Clan[], c: Record<string, number>, b: Record<string, string>): WandClan[] {
        return liste.map((clan) => ({
            name: clan.nameDB || clan.tag,
            tag: clan.tag,
            pfad: `${gameType}/clan/${clan.tag.replace('#', '')}`,
            wappen: wappenKlein(getClanBadgeUrl(clan)) ?? null,
            mitglieder: clan.tag in c ? c[clan.tag] : null,
            bedingung: clan.tag in b ? b[clan.tag] : undefined,
        }));
    }

    function gruppenZeile(liste: Clan[]): string {
        const z = liste.filter((c) => c.tag in counts).map((c) => counts[c.tag]);
        const n = `${liste.length} ${liste.length === 1 ? wort.replace(/s$/, '') : wort}`;
        if (z.length < liste.length) return n;
        const frei = z.reduce((a, b) => a + Math.max(0, MAX[gameType] - b), 0);
        return `${n}, ${frei === 0 ? 'alle voll' : `${frei} ${frei === 1 ? 'Platz' : 'Plätze'} frei`}`;
    }

    async function loadClans() {
        // Die Detailseite lädt ihren Clan selbst – vorher wartete sie erst auf die ganze Liste.
        if (clanTag) {
            loading = false;
            return;
        }
        const prefix = apiPrefix;
        const vorrat = ausVorrat<Clan[]>(`clans${prefix}`);
        if (vorrat) {
            allClans = vorrat;
            counts = { ...(ausVorrat<Record<string, number>>(`zahlen${prefix}`) ?? {}) };
            bedingungen = { ...(ausVorrat<Record<string, string>>(`bedingung${prefix}`) ?? {}) };
            loading = false;
        } else {
            loading = true;
        }
        error = null;
        try {
            const response = await fetch(`${apiBaseUrl}${prefix}/clans`);
            if (!response.ok) throw new Error(`HTTP ${response.status}`);
            const data = await response.json();
            if (prefix !== apiPrefix) return;
            allClans = Array.isArray(data)
                ? data.sort((a, b) => (a.index || 0) - (b.index || 0))
                : [];
            merke(`clans${prefix}`, allClans);
            loading = false;
            loadCounts(allClans, prefix);
            loadBedingungen(allClans, prefix, gameType);
        } catch (e) {
            // Mit Vorrat bleibt die alte Liste stehen; ohne gibt es die Fehlermeldung.
            if (!vorrat) error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        loadClans();
    });

    // Reload when game type changes
    $: if (apiPrefix) {
        loadClans();
    }
</script>

<div class="clans-page">
    {#if clanTag}
        {#if gameType === 'coc'}
            <ClanDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {:else if gameType === 'bs'}
            <BSClubDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {:else}
            <CRClanDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {/if}
    {:else}
        <!-- Vereinsheim: Kopf und Reiter stehen sofort; nur die Wimpel darunter warten. -->
        <div class="hm-seite">
            <header class="hm-kopf">
                <h1 class="hm-titel">Unsere {wort}</h1>
                <p class="hm-satz">
                    {#if loading}
                        <b class="wz-ph">{erwartet.reduce((a, b) => a + b, 0)} {wort}</b> in {spielName}, zusammen
                        <b class="wz-ph">000 Mitglieder</b> und <b class="wz-ph">00 Plätze frei</b>.
                    {:else if error || filteredClans.length === 0}
                        Unsere {wort} in {spielName}.
                    {:else}
                        <b>{satz.clans}</b> in {spielName}{#if satz.leute}, zusammen <b>{satz.leute}</b> und <b>{satz.frei}</b>{/if}.
                    {/if}
                    Volle {wort} hängen grau, ein Klick auf den Wimpel zeigt die Aufstellung.
                </p>
            </header>

            <nav class="hm-reiter wz-reiter" aria-label="Spiel">
                {#each REITER as r}
                    <a
                        href="/{r.spiel}/clans"
                        class:aktiv={r.spiel === gameType}
                        aria-current={r.spiel === gameType ? 'page' : undefined}
                        on:click={(e) => go(e, `${r.spiel}/clans`)}
                        ><span class="wz-faehnchen {r.spiel}" aria-hidden="true"></span>{r.name}</a
                    >
                {/each}
            </nav>

            {#if loading}
                <div class="skelett wz-flaeche" role="status" aria-busy="true">
                    <span class="nur-vorleser">{wort} werden geladen …</span>
                    {#each erwartet as n}
                        <section class="wz-gruppe" aria-hidden="true">
                            <div class="wz-gruppenkopf">
                                <span class="sk wz-sk-titel"></span>
                                <span class="wz-sk-text"><span class="sk"></span><span class="sk"></span></span>
                            </div>
                            <ClansWand typ={gameType} laedt erwartet={n} />
                        </section>
                    {/each}
                </div>
            {:else if error}
                <div class="wz-hinweis">
                    <p>Die {wort} konnten gerade nicht geladen werden ({error}). Meist hilft es, es in ein paar Sekunden noch einmal zu versuchen.</p>
                    <button class="knopf zweit" on:click={loadClans}>Erneut laden</button>
                </div>
            {:else if filteredClans.length === 0}
                <p class="wz-hinweis hm-leer">Gerade ist hier kein {gameType === 'bs' ? 'Club' : 'Clan'} eingetragen. Schau auf unserem Discord vorbei, dort erfährst du, wo gerade Platz ist.</p>
            {:else}
                <div class="wz-flaeche">
                {#each gruppen as g, i (g.titel)}
                    <section class="wz-gruppe" aria-labelledby="wz-g{i}">
                        <div class="wz-gruppenkopf">
                            <h2 id="wz-g{i}" class="hm-zwischen">{g.titel}<span class="wz-anz">{gruppenZeile(g.liste)}</span></h2>
                            <p class="wz-text">{g.text}</p>
                        </div>
                        <ClansWand typ={gameType} plaetze={MAX[gameType]} clans={wandClans(g.liste, counts, bedingungen)} beschriftung={g.titel} on:navigate />
                    </section>
                {/each}
                </div>
            {/if}
        </div>
    {/if}
</div>

<style>
    .clans-page {
        padding-bottom: 96px;
    }
    .wz-ph {
        color: transparent;
        border-radius: 3px;
        background: rgb(242 233 216 / 0.08);
    }
    .wz-reiter {
        margin-bottom: 16px;
    }
    .wz-faehnchen {
        width: 12px;
        height: 16px;
        background: var(--filz-coc);
        clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 75%, 0 100%);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.25);
    }
    .wz-faehnchen.cr { background: var(--filz-cr); }
    .wz-faehnchen.bs { background: var(--filz-bs); }

    /* Die Gruppen hängen nebeneinander an der Wand, so weit sie passen (F2P und Extra teilen sich
       am PC eine Reihe); jede Gruppe ist so breit wie ihre Wimpel, mindestens aber eine Textspalte. */
    .wz-flaeche {
        display: flex;
        flex-wrap: wrap;
        gap: 56px 72px;
        /* Wimpel auf eine Höhe, auch wenn der Erklärtext verschieden lang ist */
        align-items: end;
        padding-top: 48px;
    }
    .wz-gruppe {
        display: grid;
        grid-template-columns: minmax(320px, max-content);
        align-content: start;
        max-width: 100%;
    }
    .wz-gruppenkopf {
        margin-bottom: 24px;
    }
    .wz-anz {
        display: block;
        margin-top: 4px;
        font-weight: 400;
        font-size: var(--h-s);
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .wz-text {
        /* trägt nicht zur Breite bei: die Gruppe ist so breit wie ihre Wimpel */
        width: 0;
        min-width: min(100%, 60ch);
        margin-top: 8px;
        color: var(--leise);
        font-size: var(--h-s);
        max-width: 60ch;
        text-wrap: pretty;
    }
    .wz-hinweis {
        padding: 48px 0;
        max-width: 60ch;
        display: grid;
        gap: 16px;
        justify-items: start;
    }
    .wz-sk-titel {
        display: block;
        height: 1.4em;
        width: 180px;
    }
    .wz-sk-text {
        display: grid;
        gap: 10px;
    }
    .wz-sk-text .sk {
        display: block;
        height: 0.9em;
    }
    .wz-sk-text .sk + .sk {
        width: 60%;
    }
    @media (max-width: 1000px) {
        .wz-flaeche {
            gap: 48px;
            padding-top: 40px;
        }
        .wz-gruppe {
            width: 100%;
            grid-template-columns: minmax(0, 1fr);
        }
        .wz-gruppenkopf {
            margin-bottom: 20px;
        }
    }
</style>
