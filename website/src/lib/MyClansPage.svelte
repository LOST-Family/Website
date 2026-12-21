<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { user, loading as authLoading, login, type GameType } from './auth';
    import Skelett from './Skelett.svelte';
    import { getClanBadgeUrl } from './clanDisplay';
    import Tuerschild from './heim/arbeit-tuerschild.svelte';
    import './heim/arbeit.css';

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

<div class="hm-seite ar-flaeche meine">
    <section class="hm-kopf ar-kopf">
        <h1 class="hm-titel mittel">Deine Clans</h1>
        <p class="hm-satz">Alle Clans der LOST Family, in denen deine verknüpften Accounts gerade spielen.</p>
    </section>

    {#if loading}
        <div class="gruppen">
            <section class="hm-brett"><div class="sk-titel skelett" aria-hidden="true"><span class="sk"></span></div><Skelett anzahl={3} titel="Deine Clans werden geladen" /></section>
        </div>
    {:else if !$user}
        <div class="ab">
            <div>
                <p class="hm-leer">Melde dich mit Discord an, dann stehen hier die Clans, in denen deine verknüpften Accounts sind.</p>
                <button class="knopf" on:click={login}>Mit Discord anmelden</button>
            </div>
            <Tuerschild />
        </div>
    {:else if error}
        <div class="hm-brett">
            <p class="fehler">{error}</p>
            <button class="knopf zweit klein" on:click={loadMyClans}>Erneut versuchen</button>
        </div>
    {:else if gruppen.length === 0}
        <div class="hm-brett">
            <p class="hm-leer">Keiner deiner verknüpften Accounts ist gerade in einem Clan der LOST Family. Such dir einen aus und schau dir den Kader an.</p>
            <button class="knopf" on:click={() => dispatch('navigate', 'coc/clans')}>Clans entdecken</button>
        </div>
    {:else}
        <div class="gruppen">
            {#each gruppen as g}
                <section class="hm-brett">
                    <div class="ar-brett-kopf">
                        <h2 class="hm-zwischen">{g.name}</h2>
                        <span>{g.liste.length} {g.liste.length === 1 ? (g.name === 'Brawl Stars' ? 'Club' : 'Clan') : (g.name === 'Brawl Stars' ? 'Clubs' : 'Clans')}</span>
                    </div>
                    <ul class="hm-liste">
                        {#each g.liste as clan}
                            {@const badge = getClanBadgeUrl(clan)}
                            <li>
                                <a
                                    class="mein"
                                    href="/{clan.gameType || 'coc'}/clan/{clan.tag.replace('#', '')}"
                                    on:click={(e) => go(e, `${clan.gameType || 'coc'}/clan/${clan.tag.replace('#', '')}`)}
                                >
                                    {#if badge}
                                        <img src={badge} alt="" width="40" height="40" loading="lazy" />
                                    {:else}
                                        <span class="platzhalter">{(clan.nameDB || 'C').charAt(0)}</span>
                                    {/if}
                                    <span class="wer">
                                        <span class="name">{clan.nameDB || clan.tag}</span>
                                        <span class="mono">{clan.tag}</span>
                                    </span>
                                    <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round" /></svg>
                                </a>
                            </li>
                        {/each}
                    </ul>
                </section>
            {/each}
        </div>
    {/if}
</div>

<style>
    .gruppen {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 440px), 1fr));
        gap: 24px;
        align-items: start;
    }
    .sk-titel .sk {
        height: 22px;
        width: 160px;
        margin: 4px 0 18px;
    }
    .ab {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        align-items: center;
        gap: 40px 64px;
        padding-top: 8px;
    }
    .ab .hm-leer {
        color: #e0d5c0;
        margin-bottom: 24px;
    }
    .mein {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) 16px;
        gap: 16px;
        align-items: center;
        min-height: 64px;
        padding: 10px 8px;
        margin: 0 -8px;
        border-radius: var(--radius);
    }
    .mein:hover {
        background: rgb(242 233 216 / 0.04);
    }
    .mein:hover .pf {
        color: var(--akzent);
    }
    .mein img {
        width: 40px;
        height: 40px;
        object-fit: contain;
    }
    .wer {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }
    .name {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
        overflow-wrap: anywhere;
    }
    .pf {
        width: 16px;
        height: 16px;
        color: var(--leise);
    }
    .platzhalter {
        width: 40px;
        height: 40px;
        display: grid;
        place-items: center;
        border-radius: 50%;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--leise);
    }
    @media (max-width: 860px) {
        .ab {
            grid-template-columns: minmax(0, 1fr);
        }
        .ab > :global(:last-child) {
            justify-self: center;
        }
    }
    /* letzte Zeile auf dem Brett ohne Haarlinie (die Brettkante schließt ab) */
    .hm-liste > li:last-child { border-bottom: 0; }
</style>
