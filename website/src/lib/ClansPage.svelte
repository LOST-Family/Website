<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { zahlImSpiel, zahlAusBotliste } from './mitgliederzahl';
    import ClanDetailPage from './ClanDetailPage.svelte';
    import CRClanDetailPage from './CRClanDetailPage.svelte';
    import BSClubDetailPage from './BSClubDetailPage.svelte';
    import { getApiPrefix, type GameType } from './auth';
    import { getClanBadgeUrl, wappenKlein } from './clanDisplay';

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

    let allClans: Clan[] = [];
    let loading = true;
    let error: string | null = null;

    $: apiPrefix = getApiPrefix(gameType);

    $: filteredClans = clanTag
        ? allClans.filter((c) => c.tag === clanTag)
        : allClans;

    // CoC specific clan groupings
    $: f2pClans =
        gameType === 'coc'
            ? filteredClans.filter((clan) =>
                  (clan.nameDB || '').toUpperCase().includes('F2P')
              )
            : [];

    $: extraClans =
        gameType === 'coc'
            ? filteredClans.filter((clan) => {
                  const name = (clan.nameDB || '').toUpperCase();
                  return name.includes('GP') || name.includes('ANTHRAZIT');
              })
            : [];

    $: normalClans =
        gameType === 'coc'
            ? filteredClans.filter(
                  (clan) =>
                      !f2pClans.includes(clan) && !extraClans.includes(clan)
              )
            : filteredClans;

    const MAX: Record<GameType, number> = { coc: 50, cr: 50, bs: 30 };
    const REITER: { spiel: GameType; name: string }[] = [
        { spiel: 'coc', name: 'Clash of Clans' },
        { spiel: 'cr', name: 'Clash Royale' },
        { spiel: 'bs', name: 'Brawl Stars' },
    ];
    // Mitgliederzahl je Clan-Tag, kommt nach der Liste nach
    let counts: Record<string, number> = {};

    function go(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)
            return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }

    function nr(clan: Clan, i: number): string {
        return String(clan.index > 0 ? clan.index : i + 1).padStart(2, '0');
    }

    async function loadCounts(list: Clan[], prefix: string) {
        // Zahl aus dem Spiel (Backend hängt sie an die Liste); nur wo sie fehlt,
        // auf die Bot-Liste zurückfallen (siehe mitgliederzahl.ts).
        counts = {};
        for (const c of list) {
            const n = zahlImSpiel(c);
            if (n !== null) counts[c.tag] = n;
        }
        counts = counts;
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
                    } catch {
                        /* Zahl bleibt einfach weg */
                    }
                }),
        );
    }

    $: wort = gameType === 'bs' ? 'Clubs' : 'Clans';
    $: gesamt = Object.values(counts).reduce((a, b) => a + b, 0);

    $: gruppen =
        gameType === 'coc'
            ? [
                  {
                      titel: 'F2P Clans',
                      text: 'Unsere Free-to-Play Clans in Clash of Clans. Free-to-Play heißt, dass kein Cent in einen Account investiert wurde.',
                      liste: f2pClans,
                  },
                  {
                      titel: 'Extra Clans',
                      text: 'LOST GP ist eine Option zwischen einem F2P Clan und einem normalen Clan. Hier sind Goldpässe und Eventpässe erlaubt. Anthrazit dient hauptsächlich für 2. Accounts',
                      liste: extraClans,
                  },
                  {
                      titel: 'Normale Clans',
                      text: 'In diesen Clans sind alle Spieler willkommen. LOST 3 ist unser Push-Clan und versucht jede Saison Spitzenergebnisse zu erzielen.',
                      liste: normalClans,
                  },
              ].filter((g) => g.liste.length > 0)
            : [
                  {
                      titel:
                          gameType === 'bs'
                              ? 'Brawl Stars Clubs'
                              : 'Clash Royale Clans',
                      text:
                          gameType === 'bs'
                              ? 'Unsere Clubs in Brawl Stars. Tritt einem Club bei und sammelt gemeinsam Trophäen!'
                              : 'Unsere Clans in Clash Royale. Tritt einem Clan bei und kämpfe gemeinsam!',
                      liste: normalClans,
                  },
              ];

    async function loadClans() {
        loading = true;
        error = null;
        try {
            const response = await fetch(`${apiBaseUrl}${apiPrefix}/clans`);
            if (!response.ok) throw new Error(`HTTP ${response.status}`);
            const data = await response.json();
            allClans = Array.isArray(data)
                ? data.sort((a, b) => (a.index || 0) - (b.index || 0))
                : [];
            loading = false;
            if (!clanTag) loadCounts(allClans, apiPrefix);
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unknown error';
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
    {#if loading}
        <p class="hinweis kasten">Clans werden geladen …</p>
    {:else if error}
        <div class="kasten">
            <p class="fehler">Clans konnten nicht geladen werden ({error}).</p>
            <button class="knopf zweit klein" on:click={loadClans}>Erneut versuchen</button>
        </div>
    {:else if clanTag}
        {#if gameType === 'coc'}
            <ClanDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {:else if gameType === 'bs'}
            <BSClubDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {:else}
            <CRClanDetailPage {theme} {apiBaseUrl} {clanTag} {backPath} on:navigate />
        {/if}
    {:else}
        <section class="seitenkopf">
            <h1 class="d">Unsere <span class="eis">{wort}</span></h1>
            <p class="neben">
                {filteredClans.length} {wort}{#if gesamt > 0}, {gesamt} Mitglieder{/if}. Such dir einen aus und schau dir den Kader an.
            </p>
        </section>
        <div class="reiter viele">
            {#each REITER as r}
                <a
                    href="/{r.spiel}/clans"
                    class:aktiv={r.spiel === gameType}
                    aria-current={r.spiel === gameType ? 'page' : undefined}
                    on:click={(e) => go(e, `${r.spiel}/clans`)}>{r.name}</a
                >
            {/each}
        </div>

        {#if filteredClans.length === 0}
            <p class="hinweis kasten">Derzeit sind keine {wort} verfügbar.</p>
        {/if}
        {#each gruppen as g}
            <section class="gruppe">
                <h2 class="d">{g.titel}</h2>
                <p class="leise beschr">{g.text}</p>
                <div class="liste">
                    {#each g.liste as clan, i}
                        {@const f = clan.tag in counts ? MAX[gameType] - counts[clan.tag] : null}
                        {@const badge = wappenKlein(getClanBadgeUrl(clan))}
                        <a
                            class="zeile"
                            href="/{gameType}/clan/{clan.tag.replace('#', '')}"
                            on:click={(e) => go(e, `${gameType}/clan/${clan.tag.replace('#', '')}`)}
                        >
                            <span class="nr mono leise">{nr(clan, i)}</span>
                            {#if badge}
                                <img src={badge.src} srcset={badge.srcset} sizes="44px" alt="" width="44" height="44" loading="lazy" />
                            {:else}
                                <span class="platzhalter">{(clan.nameDB || 'C').charAt(0)}</span>
                            {/if}
                            <span>
                                <span class="name">{clan.nameDB || clan.tag}</span>
                                <span class="tag mono leise">{clan.tag}</span>
                            </span>
                            <span class="zahl mono">{#if clan.tag in counts}{counts[clan.tag]}/{MAX[gameType]}{/if}</span>
                            <span class="platz">
                                {#if f === null}
                                    &nbsp;
                                {:else if f <= 0}
                                    <span class="status-voll">Voll</span>
                                {:else}
                                    {f} {f === 1 ? 'Platz' : 'Plätze'} frei
                                {/if}
                            </span>
                            <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round" /></svg>
                        </a>
                    {/each}
                </div>
            </section>
        {/each}
    {/if}
</div>

<style>
    .kasten {
        padding: 48px var(--rand);
    }
    .gruppe {
        padding: 48px var(--rand) 0;
    }
    .gruppe h2 {
        font-size: var(--t-xl);
    }
    .beschr {
        max-width: 60ch;
        margin: 8px 0 24px;
        font-size: var(--t-s);
    }
    .clans-page {
        padding-bottom: 96px;
    }
    .platzhalter {
        width: 44px;
        height: 44px;
        display: grid;
        place-items: center;
        border-radius: 50%;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--leise);
    }
    @media (max-width: 720px) {
        .platzhalter {
            width: 36px;
            height: 36px;
        }
    }
</style>
