<script lang="ts">
    // Die CWL-Seite als Spielplan im Vereinsheim (Lauf vereinsheim-rest/cwl, 21.12.2026): eine Holztafel,
    // je Clanfamilie ein Raster aus den letzten fünf Saisons. Die aktuelle Saison ist die hervorgehobene
    // Spalte, Hauptclans hängen als Messingschild daran (antippbar → Clanseite), Ableger stehen als Text.
    // Daten und Filter unverändert; nur der Aufbau ist neu (vorher je Clan eine eigene Tabelle, 11 000 px hoch).
    import { onMount } from 'svelte';
    import { wappenKlein } from './clanDisplay';
    import { kalender, stand, datumLang, MONAT } from './heim/daten';
    import { ligaKurz, saisonName, spalten, trend, bilanz, anzahl, anker } from './heim/cwl-daten';

    export let theme: 'dark' | 'light';
    export let apiBaseUrl: string;

    interface SideClan {
        clan_tag: string;
        name: string;
        belongs_to: string | null;
        display_index: number;
        badge_url?: string;
    }

    interface CWLStats {
        clan_tag: string;
        season: string;
        league_id: number | null;
        league_name: string | null;
        league_badge_url: string | null;
        rank: number | null;
    }

    interface SideClanCwlHistory {
        clan: SideClan;
        history: CWLStats[];
    }

    interface MainClan {
        tag: string;
        name?: string;
        nameDB?: string;
        index: number;
    }

    let sideClansHistory: SideClanCwlHistory[] = [];
    let mainClans: MainClan[] = [];
    let loading = true;
    let error: string | null = null;

    // Kalender wie auf der Startseite (heim/daten.ts): läuft die Liga, sonst wann die nächste beginnt.
    const termin = kalender().find((t) => t.id === 'cwl')!;
    const lage = stand(termin);

    onMount(laden);

    async function laden() {
        loading = true;
        error = null;
        try {
            const [sideClansRes, mainClansRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/sideclans`),
                fetch(`${apiBaseUrl}/api/coc/clans`, {
                    credentials: 'include',
                }),
            ]);

            if (!sideClansRes.ok || !mainClansRes.ok) {
                throw new Error('Server antwortet gerade nicht');
            }

            sideClansHistory = await sideClansRes.json();
            const mcData = await mainClansRes.json();
            mainClans = Array.isArray(mcData) ? mcData : mcData.clans || [];
            loading = false;
        } catch (e: any) {
            error = e.message;
            loading = false;
        }
    }

    // Reactive grouped clans
    $: groupedClans = (() => {
        if (!Array.isArray(mainClans)) return [];

        const groups: Record<string, SideClanCwlHistory[]> = {};

        // Group by parent tag
        sideClansHistory.forEach((item) => {
            // Use parent tag if available, otherwise its own tag
            let parentTag = (item.clan.belongs_to || item.clan.clan_tag)
                .trim()
                .toUpperCase();

            // Normalize parentTag to ensure consistent grouping
            if (!parentTag.startsWith('#')) {
                parentTag = '#' + parentTag;
            }

            // Normalize tags for comparison
            let itemTag = item.clan.clan_tag.trim().toUpperCase();
            if (!itemTag.startsWith('#')) itemTag = '#' + itemTag;

            // EXCLUSION: Don't show clans where the latest history entry is "Unranked"
            // or if there is no history at all.
            // EXCEPT for main clans which define a group.
            const isSelfParent = parentTag === itemTag;
            const latestLeague =
                item.history.length > 0 ? item.history[0].league_name : null;

            if (
                !isSelfParent &&
                (!latestLeague || latestLeague === 'Unranked')
            ) {
                return;
            }

            if (!groups[parentTag]) {
                groups[parentTag] = [];
            }
            groups[parentTag].push(item);
        });

        const fallbackNames: Record<string, string> = {
            '#2YUPV0UYC': 'LOST 3',
            '#2LU2V2LPU': 'LOST 4',
            '#2QC0QQPQ2': 'LOST 5',
            '#2YVPC20UY': 'LOST 6 EX / Vegan',
            '#2J8UG90R2': 'LOST 7',
            '#2820UPPQC': 'Lost F2P & LOST F2P 2',
        };

        // Convert to sorted array of groups
        return Object.entries(groups)
            .map(([parentTag, clans]) => {
                const tagFull = parentTag; // Already normalized in the forEach

                // 1. Try to find the name from mainClans (fetched from API)
                let mainClan = mainClans.find((c) => {
                    const cTag = (c.tag || '').trim().toUpperCase();
                    const cTagWithHash = cTag.startsWith('#')
                        ? cTag
                        : `#${cTag}`;
                    return cTagWithHash === tagFull || cTag === tagFull;
                });

                let name = mainClan ? mainClan.name || mainClan.nameDB : null;

                // 2. Try to find the name from sideClansHistory (direct database entry)
                if (!name) {
                    const sideMain = sideClansHistory.find((s) => {
                        const sTag = s.clan.clan_tag.trim().toUpperCase();
                        const sTagWithHash = sTag.startsWith('#')
                            ? sTag
                            : '#' + sTag;
                        return sTagWithHash === tagFull;
                    });
                    if (sideMain) name = sideMain.clan.name;
                }

                // 3. Specific override for F2P as requested
                if (tagFull === '#2820UPPQC') {
                    name = 'Lost F2P & LOST F2P 2';
                }

                // 4. Try fallbackNames
                if (!name) {
                    name = fallbackNames[tagFull];
                }

                // 5. Ultimate fallback to the tag itself or "Unknown Group"
                const finalName = name || parentTag || 'Other Clans';

                return {
                    parentTag,
                    parentName: finalName,
                    index: mainClan ? mainClan.index || 999 : 999,
                    isMainClan: !!mainClan || !!fallbackNames[tagFull],
                    clans: clans.sort((a, b) => {
                        // Priority 1: Main clan always first
                        const aTagRaw = a.clan.clan_tag.trim().toUpperCase();
                        const bTagRaw = b.clan.clan_tag.trim().toUpperCase();
                        const aTag = aTagRaw.startsWith('#')
                            ? aTagRaw
                            : '#' + aTagRaw;
                        const bTag = bTagRaw.startsWith('#')
                            ? bTagRaw
                            : '#' + bTagRaw;
                        if (aTag === tagFull) return -1;
                        if (bTag === tagFull) return 1;

                        // Priority 2: Use display_index from backend (0 is last)
                        if (a.clan.display_index !== b.clan.display_index) {
                            const aIdx =
                                a.clan.display_index === 0
                                    ? 1000
                                    : a.clan.display_index;
                            const bIdx =
                                b.clan.display_index === 0
                                    ? 1000
                                    : b.clan.display_index;
                            return aIdx - bIdx;
                        }

                        // Priority 3: Alphabetical fallback
                        return (a.clan.name || '').localeCompare(
                            b.clan.name || '',
                        );
                    }),
                };
            })
            // Nur Gruppen mit einem Hauptclan an der Spitze. Das ist Absicht und
            // kein Versehen: die Seite zeigt die Clanfamilien — beide F2P
            // gebündelt, LOST 3 bis 7, LOST GP und Anthrazit, jeweils mit ihren
            // Ablegern. Ein Clan, der keinem Hauptclan zugeordnet ist (Die
            // %losen, Deutsch Aktiv, BitteAufgeben #U8L9QQP), gehört in keine
            // dieser Familien und steht deshalb auch nicht auf der Seite.
            // Am 19.09.2026 einmal entfernt und auf Jonas' Ansage wieder
            // eingesetzt — wer einen Clan vermisst, ordnet ihn in sideclans
            // einem Hauptclan zu, statt diesen Filter anzufassen.
            .filter((group) => group.isMainClan)
            .sort((a, b) => a.index - b.index);
    })();

    // Die Abzeichen kommen ausschließlich aus dem eigenen Ordner. Das Feld
    // league_badge_url aus dem Backend ist als Rückfall unbrauchbar: die dort
    // hinterlegten api-assets-Adressen liefern allesamt dasselbe rot-weiße
    // Platzhalterschild (am 19.09.2026 für alle 13 vorkommenden Adressen
    // nachgemessen, identische Prüfsumme). Ein fehlendes Abzeichen bleibt
    // deshalb leer, statt eine falsche Liga vorzutäuschen.
    function getLocalBadgeUrl(leagueName: string | null) {
        if (!leagueName || leagueName === 'Unranked') return null;

        // Map "Bronze League III" to "Bronze_3", etc.
        const name = leagueName.replace(' League', '').trim();
        const parts = name.split(' ');
        if (parts.length > 2) return null;

        const tier = parts[0]; // e.g., "Bronze"
        const rankRoman = parts[1]; // e.g., "III"

        // Seit dem CWL-Umbau gibt es mit "Legend League" eine Liga ohne
        // Stufenzahl. Sie liegt als _1 im Ordner, damit das Muster
        // Icon_HV_CWL_<Stufe>_<Zahl>.png geschlossen bleibt — Vite löst den
        // Pfad unten über genau dieses Muster auf.
        let rankNumber = '';
        if (rankRoman === undefined) rankNumber = '1';
        else if (rankRoman === 'I') rankNumber = '1';
        else if (rankRoman === 'II') rankNumber = '2';
        else if (rankRoman === 'III') rankNumber = '3';
        else return null;

        // Ensure first letter is capitalized for the filename
        const tierFormatted =
            tier.charAt(0).toUpperCase() + tier.slice(1).toLowerCase();

        // Using relative path to assets folder
        try {
            return new URL(
                `../assets/Clash Of Clans/CWL Leagues/Icon_HV_CWL_${tierFormatted}_${rankNumber}.png`,
                import.meta.url,
            ).href;
        } catch (e) {
            return null;
        }
    }

    // ---------------------------------------------------------------- Spielplan
    const normTag = (t: string) => {
        const x = t.trim().toUpperCase();
        return x.startsWith('#') ? x : '#' + x;
    };
    $: hauptTags = new Set(mainClans.map((c) => normTag(c.tag || '')));
    $: alleVerlaeufe = groupedClans.flatMap((g) => g.clans.map((c) => c.history));
    $: saisons = spalten(alleVerlaeufe);
    $: zaehler = bilanz(alleVerlaeufe);
    $: clanZahl = alleVerlaeufe.length;
    $: neueste = saisons.length ? saisonName(saisons[0]) : null;

    // Am Handy stehen zuerst nur die aktuellen Ligen (Hick): die vier Saisons davor holt ein Knopf dazu.
    // Am PC passt alles als Raster nebeneinander, dort gibt es den Knopf nicht.
    let verlaufZeigen = false;

    /** Eintrag eines Clans für eine Spalte (oder nichts, wenn er in der Saison nicht gespielt hat). */
    const inSaison = (h: CWLStats[], season: string) => h.find((x) => x.season === season) ?? null;

    /** Hauptclan mit eigener Clanseite? Dann hängt er als Messingschild an der Tafel. */
    const istHaupt = (tag: string, parentTag: string) => normTag(tag) === parentTag && hauptTags.has(parentTag);
    const clanPfad = (tag: string) => 'coc/clan/' + encodeURIComponent(normTag(tag).slice(1));

    // In der SPA bleiben, ohne App.svelte anzufassen: App hört auf popstate und liest dann den Pfad.
    function geh(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        history.pushState({}, '', '/' + pfad);
        dispatchEvent(new PopStateEvent('popstate'));
        scrollTo({ top: 0 });
    }
</script>

<div class="hm-seite cw-seite">
    <header class="hm-kopf cw-kopf">
        <h1 class="hm-titel">Clankriegsliga</h1>
        <div class="cw-satz-block">
            <p class="hm-satz cw-satz" aria-busy={loading}>
                {#if loading}
                    <b><span class="cw-platzhalter">00 Clans</span></b> aus <b><span class="cw-platzhalter">0 Familien</span></b> spielen bei uns die
                    Clankriegsliga. Im <span class="cw-platzhalter">Dezember</span> gab es
                    <b><span class="cw-platzhalter">0 Aufstiege</span></b> und <b><span class="cw-platzhalter">0 Abstiege</span></b>.
                {:else if clanZahl}
                    <b>{anzahl(clanZahl, 'Clan', 'Clans')}</b> aus <b>{anzahl(groupedClans.length, 'Familie', 'Familien')}</b> spielen bei uns die
                    Clankriegsliga.{#if neueste}{' '}Im {neueste.monat} gab es <b>{anzahl(zaehler.auf, 'Aufstieg', 'Aufstiege')}</b> und
                        <b>{anzahl(zaehler.ab, 'Abstieg', 'Abstiege')}</b>.{/if}
                {:else}
                    Liga und Platz unserer Clans in der Clankriegsliga, dazu die letzten Saisons.
                {/if}
            </p>
            <p class="hm-satz cw-satz">
                {#if lage.laeuft}
                    <b>Die {MONAT[termin.von.getMonth()]}-Liga läuft,</b> {lage.text}, bis zum {termin.bis.getDate()}. {MONAT[termin.bis.getMonth()]}.
                {:else}
                    <b>Die nächste Saison</b> beginnt am {datumLang(termin.von)}, {lage.text}.
                {/if}
            </p>
        </div>
    </header>

    {#if loading}
        <div class="skelett cw-sk" role="status">
            <span class="nur-vorleser">CWL-Daten werden geladen …</span>
            <div class="cw-leiste" aria-hidden="true">
                <span class="hm-sk cw-sk-sprung"></span>
                <span class="hm-sk cw-sk-knopf"></span>
            </div>
            <div class="hm-tafel cw-tafel" aria-hidden="true">
                {#each Array(2) as _, g}
                    <div class="cw-familie">
                        <span class="hm-sk cw-sk-titel"></span>
                        {#each Array(g === 0 ? 5 : 3) as _, i}
                            <div class="cw-sk-zeile">
                                <span class="hm-sk cw-sk-clan" class:breit={i === 0}></span>
                                {#each Array(5) as _, k}<span class="hm-sk cw-sk-zelle" class:jetzt={k === 0}></span>{/each}
                            </div>
                        {/each}
                    </div>
                {/each}
            </div>
        </div>
    {:else if error}
        <div class="cw-fehler">
            <p class="fehler" role="alert">
                CWL-Daten konnten nicht geladen werden ({error}). Meist hilft es, es in ein paar Sekunden noch einmal zu versuchen.
            </p>
            <button class="knopf zweit klein" on:click={laden}>Erneut laden</button>
        </div>
    {:else if groupedClans.length === 0}
        <p class="hm-leer cw-leer">Aktuell sind keine CWL-Daten vorhanden. Sie erscheinen hier, sobald die Clans eine Saison gespielt haben.</p>
    {:else}
        <div class="cw-leiste">
            <nav class="cw-sprung" aria-label="Clanfamilien">
                <span class="cw-sprung-titel">Springen zu</span>
                <ul>
                    {#each groupedClans as g (g.parentTag)}
                        <li><a href={'#' + anker(g.parentTag)}>{g.parentName}</a></li>
                    {/each}
                </ul>
            </nav>
            <button type="button" class="knopf zweit klein cw-verlauf-knopf" aria-controls="cw-tafel" aria-expanded={verlaufZeigen} on:click={() => (verlaufZeigen = !verlaufZeigen)}>
                {verlaufZeigen ? 'Ältere Saisons ausblenden' : 'Ältere Saisons zeigen'}
            </button>
        </div>

        <div class="hm-tafel cw-tafel" id="cw-tafel" class:mit-verlauf={verlaufZeigen}>
            {#each groupedClans as { parentTag, parentName, clans } (parentTag)}
                <section class="cw-familie" id={anker(parentTag)} aria-labelledby={anker(parentTag) + '-t'}>
                    <h2 class="cw-fam-titel" id={anker(parentTag) + '-t'}>{parentName}</h2>
                    <table class="cw-plan">
                        <caption class="nur-vorleser">{parentName}: Liga und Platz der letzten Saisons</caption>
                        <thead>
                            <tr>
                                <th scope="col" class="cw-clan-kopf">Clan</th>
                                {#each saisons as s, k (s)}
                                    {@const n = saisonName(s)}
                                    <th scope="col" class:jetzt={k === 0}><abbr title={n.lang}>{n.kurz}</abbr>{#if k === 0}{' '}<span class="cw-jahr">{n.jahr}</span>{/if}</th>
                                {/each}
                            </tr>
                        </thead>
                        <tbody>
                            {#each clans as entry (entry.clan.clan_tag)}
                                {@const w = entry.clan.badge_url ? wappenKlein(entry.clan.badge_url) : null}
                                {@const t = trend(entry.history)}
                                <tr>
                                    <th scope="row" class="cw-clan">
                                        {#if istHaupt(entry.clan.clan_tag, parentTag)}
                                            {@const pfad = clanPfad(entry.clan.clan_tag)}
                                            <a class="hm-schild cw-schild" class:ohne-bild={!w} href={'/' + pfad} on:click={(e) => geh(e, pfad)}>
                                                {#if w}<img src={w.src} srcset={w.srcset} sizes="32px" width="32" height="32" alt="" loading="lazy" />{/if}
                                                <span>{entry.clan.name}</span>
                                            </a>
                                        {:else}
                                            <span class="cw-ableger">
                                                {#if w}<img src={w.src} srcset={w.srcset} sizes="28px" width="28" height="28" alt="" loading="lazy" />{:else}<span class="cw-wappen-leer"></span>{/if}
                                                <span class="cw-name">{entry.clan.name}</span>
                                            </span>
                                        {/if}
                                        <span class="mono cw-tag">{entry.clan.clan_tag}</span>
                                    </th>
                                    {#each saisons as s, k (s)}
                                        {@const e = inSaison(entry.history, s)}
                                        {@const icon = e ? getLocalBadgeUrl(e.league_name) : null}
                                        <td class:jetzt={k === 0} class:leer={!e}>
                                            <span class="cw-monat" aria-hidden="true">{saisonName(s).kurz}</span>
                                            {#if e}
                                                <span class="cw-zelle">
                                                    {#if icon}<img class="cw-ico" src={icon} alt="" width="32" height="32" loading="lazy" />{:else}<span class="cw-ico"></span>{/if}
                                                    <span class="cw-text">
                                                        <span class="cw-liga" class:ohne={!e.league_name || e.league_name === 'Unranked'}>{ligaKurz(e.league_name)}</span>
                                                        {#if e.rank}<span class="cw-platz">Platz <span class="hm-zahl">{e.rank}</span></span>{/if}
                                                        {#if k === 0 && t === 'auf'}<span class="cw-trend">Aufstieg</span>{:else if k === 0 && t === 'ab'}<span class="cw-trend">Abstieg</span>{/if}
                                                    </span>
                                                </span>
                                            {:else}
                                                <span class="cw-strich" title="Für diese Saison liegen keine Daten vor">–</span>
                                            {/if}
                                        </td>
                                    {/each}
                                </tr>
                            {/each}
                        </tbody>
                    </table>
                </section>
            {/each}
        </div>
        <p class="cw-fuss">
            Gezeigt sind die Clans unserer Familien mit ihren Ablegern. Die Hauptclans führen zur Clanseite.
        </p>
    {/if}
</div>

<style>
    .cw-seite {
        padding-bottom: 96px;
    }
    .cw-satz-block {
        display: grid;
        gap: 12px;
    }
    .cw-satz {
        font-variant-numeric: tabular-nums;
    }
    /* Platzhalter beim Laden: gleiche Breite wie der echte Text, nur unsichtbar mit Holz-Schimmer dahinter */
    .cw-platzhalter {
        color: transparent;
        border-radius: 4px;
        background: rgb(242 233 216 / 0.08);
        animation: skelett-zeigen 1ms 150ms both;
    }

    /* Sprungleiste: die Familien als Messing-Textlinks (Miller: in Gruppen, Hick: man wählt eine) */
    .cw-leiste {
        margin-bottom: 40px;
    }
    .cw-verlauf-knopf {
        display: none;
        white-space: nowrap;
    }
    .cw-sprung {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 0 24px;
    }
    .cw-sprung-titel {
        color: var(--leise);
        font-size: var(--h-s);
    }
    .cw-sprung ul {
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 0 20px;
    }
    .cw-sprung a {
        display: inline-flex;
        align-items: center;
        min-height: 44px;
        color: var(--akzent);
        font-size: var(--h-s);
        font-weight: 700;
        text-decoration: underline;
        text-decoration-thickness: 1px;
        text-underline-offset: 4px;
        white-space: nowrap;
    }
    .cw-sprung a:hover {
        color: var(--akzent-hell);
    }

    /* Die Tafel: ein Spielplan für alle Familien, Familien durch Goldlinie getrennt */
    .cw-tafel {
        padding-top: 16px;
    }
    .cw-familie {
        padding: 32px 0 24px;
        scroll-margin-top: 104px;
    }
    .cw-familie + .cw-familie {
        border-top: 1px solid var(--gold-linie);
    }
    .cw-fam-titel {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
        margin-bottom: 12px;
        text-wrap: balance;
    }
    .cw-plan {
        width: 100%;
        table-layout: fixed;
        border-collapse: collapse;
    }
    .cw-plan th,
    .cw-plan td {
        text-align: left;
        vertical-align: middle;
        border: 0;
        padding: 10px 10px;
    }
    .cw-plan thead th {
        color: var(--leise);
        font-weight: 400;
        font-size: var(--h-s);
        padding-top: 4px;
        padding-bottom: 8px;
        border-bottom: 1px solid var(--gold-linie);
    }
    .cw-plan thead th.jetzt {
        width: 18%;
        color: var(--text);
        font-weight: 700;
    }
    .cw-plan abbr {
        text-decoration: none;
    }
    .cw-jahr {
        font-weight: 400;
        color: var(--leise);
    }
    .cw-clan-kopf {
        width: 23%;
        padding-left: 0 !important;
    }
    .cw-plan tbody tr + tr > * {
        border-top: 1px solid rgb(242 233 216 / 0.07);
    }
    /* Die laufende/letzte Saison ist die hervorgehobene Spalte des Spielplans (Fläche, nicht Messing) */
    .cw-plan .jetzt {
        background: rgb(242 233 216 / 0.045);
    }
    .cw-clan {
        padding-left: 0 !important;
        font-weight: 400;
    }
    .cw-clan > * {
        vertical-align: middle;
    }
    .cw-schild {
        max-width: 100%;
    }
    .cw-schild span {
        overflow: hidden;
        text-overflow: ellipsis;
    }
    .cw-ableger {
        display: inline-flex;
        align-items: center;
        gap: 10px;
        min-height: 44px;
        padding-left: 6px;
        max-width: 100%;
    }
    .cw-ableger img,
    .cw-wappen-leer {
        width: 28px;
        height: 28px;
        flex: none;
        object-fit: contain;
    }
    .cw-name {
        font-weight: 700;
        overflow-wrap: anywhere;
    }
    .cw-tag {
        display: block;
        margin: 2px 0 0 6px;
        font-size: 0.8125rem;
        color: var(--leise);
        letter-spacing: 0.02em;
    }
    .cw-schild + .cw-tag {
        margin-top: 4px;
    }

    .cw-zelle {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
    }
    .cw-ico {
        width: 28px;
        height: 28px;
        flex: none;
        object-fit: contain;
    }
    .jetzt .cw-ico {
        width: 40px;
        height: 40px;
    }
    .cw-text {
        display: flex;
        flex-direction: column;
        min-width: 0;
        line-height: 1.25;
    }
    .cw-liga {
        font-size: var(--h-s);
    }
    .jetzt .cw-liga {
        font-weight: 700;
    }
    .cw-liga.ohne,
    .cw-platz {
        color: var(--leise);
    }
    .cw-platz {
        font-size: var(--h-s);
    }
    .jetzt .cw-platz {
        color: #e0d5c0;
    }
    .cw-trend {
        font-size: var(--h-s);
        font-style: italic;
        color: #e0d5c0;
    }
    .cw-strich {
        color: var(--leise);
        padding-left: 42px;
    }
    .cw-monat {
        display: none;
    }
    .cw-fuss {
        margin-top: 40px;
        color: var(--leise);
        font-size: var(--h-s);
        max-width: 60ch;
    }
    .cw-fehler {
        display: grid;
        justify-items: start;
        gap: 12px;
    }
    .cw-leer {
        padding-bottom: 48px;
    }

    /* Skelett in der Form der Tafel */
    .cw-sk-sprung {
        width: min(720px, 100%);
        height: 28px;
        margin: 8px 0;
    }
    .cw-sk-knopf {
        display: none;
        width: 220px;
        height: 44px;
        border-radius: 999px;
    }
    .cw-sk-titel {
        width: 180px;
        height: 1.4em;
        margin-bottom: 16px;
    }
    .cw-sk-zeile {
        display: grid;
        grid-template-columns: 23% 18% repeat(4, minmax(0, 1fr));
        gap: 12px;
        align-items: center;
        min-height: 68px;
    }
    .cw-sk-clan {
        width: 70%;
        height: 28px;
    }
    .cw-sk-clan.breit {
        width: 80%;
        height: 44px;
    }
    .cw-sk-zelle {
        width: 80%;
        height: 32px;
    }

    /* Handy: jede Zeile wird zum Block – Clan, darunter groß die aktuelle Saison, darunter die vier davor als Reihe */
    @media (max-width: 760px) {
        .cw-leiste {
            display: grid;
            gap: 12px;
            margin-bottom: 32px;
        }
        .cw-verlauf-knopf {
            display: inline-flex;
            justify-self: start;
        }
        /* Familien als wischbare Zeile mit weich auslaufender Kante statt vier Zeilen Links */
        .cw-sprung {
            flex-wrap: nowrap;
            gap: 0 16px;
            overflow-x: auto;
            scrollbar-width: none;
            margin: 0 calc(-1 * var(--rand));
            padding: 0 var(--rand);
            mask-image: linear-gradient(90deg, #000 85%, transparent);
        }
        .cw-sprung::-webkit-scrollbar {
            display: none;
        }
        .cw-sprung-titel {
            flex: none;
        }
        .cw-sprung ul {
            flex-wrap: nowrap;
            gap: 0 16px;
        }
        .cw-sprung li {
            flex: none;
        }
        .cw-tafel:not(.mit-verlauf) .cw-plan td:not(.jetzt) {
            display: none;
        }
        .cw-tafel:not(.mit-verlauf) .cw-plan tr {
            padding-bottom: 12px;
        }
        .cw-familie {
            padding: 24px 0 16px;
        }
        .cw-plan,
        .cw-plan tbody {
            display: block;
        }
        .cw-plan thead {
            position: absolute;
            width: 1px;
            height: 1px;
            overflow: hidden;
            clip-path: inset(50%);
        }
        .cw-plan tr {
            display: grid;
            grid-template-columns: repeat(2, minmax(0, 1fr));
            gap: 12px 12px;
            padding: 12px 0 16px;
        }
        .cw-plan tbody tr + tr > * {
            border-top: 0;
        }
        .cw-plan tbody tr + tr {
            border-top: 1px solid var(--gold-linie);
        }
        .cw-plan th,
        .cw-plan td {
            padding: 0;
        }
        .cw-clan {
            grid-column: 1 / -1;
        }
        .cw-plan td.jetzt {
            grid-column: 1 / -1;
            background: rgb(242 233 216 / 0.045);
            border-radius: 4px;
            padding: 8px 12px;
            display: flex;
            align-items: center;
            gap: 12px;
        }
        .cw-plan td:not(.jetzt) {
            display: grid;
            grid-template-columns: 28px minmax(0, 1fr);
            column-gap: 10px;
            align-items: start;
            padding-left: 4px;
        }
        td:not(.jetzt) .cw-monat {
            grid-column: 2;
            grid-row: 1;
        }
        td:not(.jetzt) .cw-zelle {
            display: contents;
        }
        td:not(.jetzt) .cw-strich {
            grid-column: 2;
        }
        td:not(.jetzt) .cw-ico {
            grid-column: 1;
            grid-row: 1 / span 2;
            align-self: center;
        }
        td:not(.jetzt) .cw-text {
            grid-column: 2;
        }
        .cw-monat {
            display: block;
            color: var(--leise);
            font-size: var(--h-s);
            line-height: 1.3;
        }
        .jetzt .cw-monat {
            color: var(--text);
            font-weight: 700;
            min-width: 3.2em;
        }
        td:not(.jetzt) .cw-ico {
            width: 28px;
            height: 28px;
        }
        .jetzt .cw-text {
            flex-direction: row;
            flex-wrap: wrap;
            gap: 0 12px;
            align-items: baseline;
        }
        .cw-strich {
            padding-left: 0;
        }
        .cw-sk-knopf {
            display: block;
        }
        .cw-sk-zeile {
            grid-template-columns: 1fr;
            gap: 8px;
            min-height: 0;
            padding: 12px 0;
        }
        .cw-sk-zelle:not(.jetzt) {
            display: none;
        }
        .cw-sk-zelle.jetzt {
            width: 100%;
            height: 52px;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .cw-platzhalter {
            animation: none;
        }
    }
</style>
