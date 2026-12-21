<script lang="ts">
    import Skelett from './Skelett.svelte';
    import { onMount } from 'svelte';
    import { wappenKlein } from './clanDisplay';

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

    function getLeagueTrend(history: CWLStats[]) {
        if (history.length < 2) return null;
        const current = history[0].league_id;
        const previous = history[1].league_id;
        if (!current || !previous) return null;
        if (current > previous) return 'up';
        if (current < previous) return 'down';
        return 'same';
    }

    function getRankTrend(history: CWLStats[]) {
        if (history.length < 2) return null;
        const current = history[0].rank;
        const previous = history[1].rank;
        if (!current || !previous) return null;
        if (current < previous) return 'up'; // Rank 1 is better than Rank 2
        if (current > previous) return 'down';
        return 'same';
    }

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
</script>

<div class="cwl-seite">
    <section class="seitenkopf">
        <h1 class="d">CWL</h1>
        <p class="neben">
            Clankriegsliga: Liga und Platzierung unserer CoC-Clans, dazu die letzten Saisons.
        </p>
    </section>

    {#if loading}
        <section class="abschnitt gruppe"><Skelett anzahl={5} titel="CWL-Daten werden geladen" /></section>
    {:else if error}
        <div class="rand-x fehlerblock">
            <p class="fehler" role="alert">
                CWL-Daten konnten nicht geladen werden ({error}). Meist hilft es, es in ein paar Sekunden noch einmal zu versuchen.
            </p>
            <button class="knopf zweit klein" on:click={laden}>Erneut laden</button>
        </div>
    {:else if groupedClans.length === 0}
        <p class="hinweis rand-x">Aktuell sind keine CWL-Daten vorhanden.</p>
    {:else}
        {#each groupedClans as { parentTag, parentName, clans } (parentTag)}
            <section class="abschnitt gruppe">
                <div class="abschnitt-kopf">
                    <h2>{parentName}</h2>
                </div>
                <div class="liste">
                    {#each clans as entry (entry.clan.clan_tag)}
                        {@const current = entry.history[0]}
                        {@const trend = getLeagueTrend(entry.history)}
                        <div class="cwl-clan">
                            <div class="cwl-zeile">
                                {#if entry.clan.badge_url}
                                    {@const w = wappenKlein(entry.clan.badge_url)}
                                    <img
                                        src={w?.src}
                                        srcset={w?.srcset}
                                        sizes="32px"
                                        alt=""
                                        class="wappen"
                                        width="32"
                                        height="32"
                                    />
                                {:else}
                                    <span class="wappen"></span>
                                {/if}
                                <span class="wer">
                                    <span class="name">{entry.clan.name}</span>
                                    <span class="tag mono unter"
                                        >{entry.clan.clan_tag}</span
                                    >
                                </span>
                                {#if current}
                                    <span class="liga">
                                        {#if getLocalBadgeUrl(current.league_name)}
                                            <img
                                                src={getLocalBadgeUrl(
                                                    current.league_name,
                                                )}
                                                alt=""
                                                class="liga-icon"
                                                width="24"
                                                height="24"
                                            />
                                        {/if}
                                        <span>{current.league_name || 'Ohne Liga'}</span>
                                        {#if trend === 'up'}
                                            <span class="trend auf" title="Aufgestiegen"
                                                >Aufstieg</span
                                            >
                                        {:else if trend === 'down'}
                                            <span class="trend ab" title="Abgestiegen"
                                                >Abstieg</span
                                            >
                                        {/if}
                                    </span>
                                {:else}
                                    <span class="liga unter">Keine CWL-Daten</span>
                                {/if}
                            </div>

                            {#if entry.history.length > 0}
                                <table class="tabelle verlauf">
                                    <thead>
                                        <tr>
                                            <th>Saison</th>
                                            <th>Liga</th>
                                            {#if entry.history.some((h) => h.rank)}<th class="r">Platz</th>{/if}
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {#each entry.history.slice(0, 5) as stat}
                                            <tr>
                                                <td class="mono">{stat.season}</td>
                                                <td>
                                                    <span class="liga-zelle">
                                                        {#if getLocalBadgeUrl(stat.league_name)}
                                                            <img
                                                                src={getLocalBadgeUrl(
                                                                    stat.league_name,
                                                                )}
                                                                alt=""
                                                                class="liga-icon klein"
                                                                width="20"
                                                                height="20"
                                                            />
                                                        {/if}
                                                        {stat.league_name || '–'}
                                                    </span>
                                                </td>
                                                {#if entry.history.some((h) => h.rank)}<td class="mono r">{stat.rank || '–'}</td>{/if}
                                            </tr>
                                        {/each}
                                    </tbody>
                                </table>
                            {/if}
                        </div>
                    {/each}
                </div>
            </section>
        {/each}
    {/if}
</div>

<style>
    .fehlerblock {
        display: grid;
        justify-items: start;
        gap: 12px;
    }
    .rand-x {
        padding-left: var(--rand);
        padding-right: var(--rand);
        margin-top: 32px;
    }
    .gruppe {
        padding-top: 48px;
        padding-bottom: 48px;
    }
    .gruppe :global(.abschnitt-kopf) {
        margin-bottom: 16px;
    }
    .gruppe :global(.abschnitt-kopf h2) {
        font-size: var(--t-xl);
        letter-spacing: -0.02em;
    }
    .cwl-clan {
        border-bottom: 1px solid var(--linie);
        padding: 16px 0 8px;
    }
    .cwl-zeile {
        display: grid;
        grid-template-columns: 32px minmax(0, 1fr) auto;
        gap: 16px;
        align-items: center;
        min-height: 48px;
    }
    .wappen {
        width: 32px;
        height: 32px;
        object-fit: contain;
    }
    .wer {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }
    .name {
        font-size: var(--t-l);
        font-weight: 600;
        letter-spacing: -0.02em;
        overflow-wrap: anywhere;
    }
    .liga {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        font-size: var(--t-m);
        justify-content: flex-end;
        text-align: right;
    }
    .liga-icon {
        width: 24px;
        height: 24px;
        object-fit: contain;
    }
    .liga-icon.klein {
        width: 20px;
        height: 20px;
    }
    .trend {
        font-size: var(--t-s);
    }
    .trend.auf {
        color: var(--eis);
    }
    .trend.ab {
        color: #ffb4a8;
    }
    .verlauf {
        table-layout: fixed;
        margin: 8px 0 0 48px;
        width: calc(100% - 48px);
    }
    .verlauf th:first-child {
        width: 120px;
    }
    .verlauf th,
    .verlauf td {
        padding: 8px 16px 8px 0;
    }
    .verlauf tbody tr:last-child td {
        border-bottom: 0;
    }
    .liga-zelle {
        display: inline-flex;
        align-items: center;
        gap: 8px;
    }
    .r {
        text-align: right;
        padding-right: 0 !important;
    }
    @media (max-width: 640px) {
        .cwl-zeile {
            grid-template-columns: 32px minmax(0, 1fr);
        }
        .liga {
            grid-column: 2;
            justify-content: flex-start;
            text-align: left;
        }
        .verlauf {
            margin-left: 0;
            width: 100%;
        }
    }
</style>
