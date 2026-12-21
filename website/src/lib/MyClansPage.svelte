<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { user, loading as authLoading, login, type GameType } from './auth';
    import Skelett from './Skelett.svelte';
    import { getClanBadgeUrl } from './clanDisplay';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;

    const dispatch = createEventDispatcher<{ navigate: string }>();

    interface Clan {
        tag: string;
        nameDB: string;
        index: number;
        badgeUrl: string;
        badgeUrls?: { large: string; medium: string; small: string };
        gameType?: GameType;
    }

    let userClans: { coc: Clan[]; cr: Clan[]; bs: Clan[] } = {
        coc: [],
        cr: [],
        bs: [],
    };
    let loading = true;
    let error: string | null = null;

    async function loadMyClans() {
        if (!$user) {
            // Solange die Anmeldung noch geprüft wird, nicht „in keinem Clan“ behaupten
            // (vorher stand das beim Laden kurz da, samt „Clans entdecken“).
            loading = $authLoading;
            return;
        }

        loading = true;
        error = null;
        try {
            const [accountsRes, cocClansRes, crClansRes, bsClansRes] =
                await Promise.all([
                    fetch(`${apiBaseUrl}/api/me/accounts`, {
                        credentials: 'include',
                    }),
                    fetch(`${apiBaseUrl}/api/coc/clans`),
                    fetch(`${apiBaseUrl}/api/cr/clans`),
                    fetch(`${apiBaseUrl}/api/bs/clans`),
                ]);

            if (!accountsRes.ok) {
                throw new Error('Fehler beim Laden der Accounts');
            }

            const accounts = await accountsRes.json();
            const allCocClans: Clan[] = cocClansRes.ok
                ? await cocClansRes.json()
                : [];
            const allCrClans: Clan[] = crClansRes.ok
                ? await crClansRes.json()
                : [];
            // 503, wenn der BS-Bot nicht konfiguriert ist — dann bleibt die
            // Liste einfach leer.
            const allBsClans: Clan[] = bsClansRes.ok
                ? await bsClansRes.json()
                : [];

            const officialCocTags = new Set(
                allCocClans.map((c) => c.tag.toUpperCase()),
            );
            const officialCrTags = new Set(
                allCrClans.map((c) => c.tag.toUpperCase()),
            );
            const officialBsTags = new Set(
                allBsClans.map((c) => c.tag.toUpperCase()),
            );

            const cocAccountClans = new Set<string>();
            const cocAccounts =
                accounts.coc || (Array.isArray(accounts) ? accounts : []);
            cocAccounts.forEach((acc: any) => {
                // Determine clan based on Upstream API (upstream_clan or clanDB) if available.
                // We exclusively use upstream data now to avoid showing non-LOST clans from Supercell API.
                const clan =
                    acc.upstream_clan && acc.upstream_clan.tag
                        ? acc.upstream_clan
                        : acc.clanDB && acc.clanDB.tag
                          ? acc.clanDB
                          : null;

                if (clan && officialCocTags.has(clan.tag.toUpperCase())) {
                    cocAccountClans.add(clan.tag.toUpperCase());
                }
            });

            const crAccountClans = new Set<string>();
            const crAccounts = accounts.cr || [];
            crAccounts.forEach((acc: any) => {
                // Determine clan based on Upstream API (upstream_clan or clanDB) if available.
                // We exclusively use upstream data now to avoid showing non-LOST clans from Supercell API.
                const clan =
                    acc.upstream_clan && acc.upstream_clan.tag
                        ? acc.upstream_clan
                        : acc.clanDB && acc.clanDB.tag
                          ? acc.clanDB
                          : null;

                if (clan && officialCrTags.has(clan.tag.toUpperCase())) {
                    crAccountClans.add(clan.tag.toUpperCase());
                }
            });

            const bsAccountClans = new Set<string>();
            const bsAccounts = accounts.bs || [];
            bsAccounts.forEach((acc: any) => {
                // In Brawl Stars heisst der Clan "club". Das Backend schreibt
                // die Bot-Antwort auf clanDB um, die Supercell-Antwort behaelt
                // ihr eigenes Feld.
                const club =
                    acc.upstream_club && acc.upstream_club.tag
                        ? acc.upstream_club
                        : acc.club && acc.club.tag
                          ? acc.club
                          : acc.clanDB && acc.clanDB.tag
                            ? acc.clanDB
                            : null;

                if (club && officialBsTags.has(club.tag.toUpperCase())) {
                    bsAccountClans.add(club.tag.toUpperCase());
                }
            });

            userClans = {
                coc: allCocClans
                    .filter((c) => cocAccountClans.has(c.tag.toUpperCase()))
                    .map((c) => ({ ...c, gameType: 'coc' as const }))
                    .sort((a, b) => (a.index || 0) - (b.index || 0)),
                cr: allCrClans
                    .filter((c) => crAccountClans.has(c.tag.toUpperCase()))
                    .map((c) => ({ ...c, gameType: 'cr' as const }))
                    .sort((a, b) => (a.index || 0) - (b.index || 0)),
                bs: allBsClans
                    .filter((c) => bsAccountClans.has(c.tag.toUpperCase()))
                    .map((c) => ({ ...c, gameType: 'bs' as const }))
                    .sort((a, b) => (a.index || 0) - (b.index || 0)),
            };
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        loadMyClans();
    });

    $: if ($user) {
        loadMyClans();
    }
    $: if (!$authLoading && !$user) loading = false;

    function navigateToClan(clan: Clan) {
        const type = clan.gameType || 'coc';
        dispatch('navigate', `${type}/clan/${clan.tag.replace('#', '')}`);
    }

    $: cocClans = userClans.coc;
    $: crClans = userClans.cr;
    $: bsClans = userClans.bs;

    $: gruppen = [
        { name: 'Clash of Clans', liste: cocClans },
        { name: 'Clash Royale', liste: crClans },
        { name: 'Brawl Stars', liste: bsClans },
    ].filter((g) => g.liste.length > 0);

    function go(e: MouseEvent, ziel: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)
            return;
        e.preventDefault();
        dispatch('navigate', ziel);
    }
</script>

<div class="my-clans-page">
    <section class="seitenkopf">
        <h1 class="d">Deine <span class="eis">Clans</span></h1>
        <p class="neben">Alle Clans der LOST Family, in denen du Mitglied bist.</p>
    </section>

    {#if loading}
        <div class="kasten"><Skelett anzahl={3} titel="Deine Clans werden geladen" /></div>
    {:else if !$user}
        <div class="kasten">
            <p class="hinweis leer">Melde dich mit Discord an, dann stehen hier die Clans, in denen deine verknüpften Accounts sind.</p>
            <button class="knopf" on:click={login}>Mit Discord anmelden</button>
        </div>
    {:else if error}
        <div class="kasten">
            <p class="fehler">{error}</p>
            <button class="knopf zweit klein" on:click={loadMyClans}>Erneut versuchen</button>
        </div>
    {:else if gruppen.length === 0}
        <div class="kasten">
            <p class="hinweis leer">Keiner deiner verknüpften Accounts ist gerade in einem Clan der LOST Family. Such dir einen aus und schau dir den Kader an.</p>
            <button class="knopf" on:click={() => dispatch('navigate', 'coc/clans')}>Clans entdecken</button>
        </div>
    {:else}
        {#each gruppen as g}
            <section class="gruppe">
                <h2 class="d">{g.name}</h2>
                <div class="liste">
                    {#each g.liste as clan}
                        {@const badge = getClanBadgeUrl(clan)}
                        <a
                            class="zeile mein"
                            href="/{clan.gameType || 'coc'}/clan/{clan.tag.replace('#', '')}"
                            on:click={(e) => go(e, `${clan.gameType || 'coc'}/clan/${clan.tag.replace('#', '')}`)}
                        >
                            <span class="nr mono leise">{clan.index > 0 ? String(clan.index).padStart(2, '0') : ''}</span>
                            {#if badge}
                                <img src={badge} alt="" width="44" height="44" loading="lazy" />
                            {:else}
                                <span class="platzhalter">{(clan.nameDB || 'C').charAt(0)}</span>
                            {/if}
                            <span>
                                <span class="name">{clan.nameDB || clan.tag}</span>
                                <span class="tag mono leise">{clan.tag}</span>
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
    .my-clans-page {
        padding-bottom: 96px;
    }
    .kasten {
        padding: 48px var(--rand);
    }
    .leer {
        padding-top: 0;
    }
    .gruppe {
        padding: 48px var(--rand) 0;
    }
    .gruppe h2 {
        font-size: var(--t-xl);
        margin-bottom: 24px;
    }
    .zeile.mein {
        grid-template-columns: 32px 44px minmax(0, 1fr) 20px;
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
        .zeile.mein {
            grid-template-columns: 36px minmax(0, 1fr) 16px;
        }
        .platzhalter {
            width: 36px;
            height: 36px;
        }
    }
</style>
