<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { fade } from 'svelte/transition';
    import { user, loading as authLoading } from './auth';
    import { getClanColor, getClanBadgeUrl } from './clanDisplay';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;

    const dispatch = createEventDispatcher<{ navigate: string }>();

    interface Clan {
        tag: string;
        nameDB: string;
        index: number;
        badgeUrl: string;
        badgeUrls?: { large: string; medium: string; small: string };
        gameType?: 'coc' | 'cr';
    }

    let allClans: Clan[] = [];
    let loading = true;
    let error: string | null = null;

    $: cocClans = allClans.filter((c) => c.gameType === 'coc');
    $: crClans = allClans.filter((c) => c.gameType === 'cr');

    async function loadClans() {
        if (!$user?.is_admin) {
            error = 'Administrator-Zutritt verweigert.';
            loading = false;
            return;
        }

        loading = true;
        error = null;
        try {
            const [cocRes, crRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/coc/clans`),
                fetch(`${apiBaseUrl}/api/cr/clans`),
            ]);

            if (!cocRes.ok) {
                if (cocRes.status === 403)
                    throw new Error(
                        'Keine Berechtigung (Admin für CoC erforderlich)',
                    );
                throw new Error(`CoC HTTP ${cocRes.status}`);
            }
            if (!crRes.ok) {
                if (crRes.status === 403)
                    throw new Error(
                        'Keine Berechtigung (Admin für CR erforderlich)',
                    );
                throw new Error(`CR HTTP ${crRes.status}`);
            }

            const cocData: Clan[] = await cocRes.json();
            const crData: Clan[] = await crRes.json();

            // Sort by index in the right order
            allClans = [
                ...cocData.map((c) => ({ ...c, gameType: 'coc' as const })),
                ...crData.map((c) => ({ ...c, gameType: 'cr' as const })),
            ].sort((a, b) => {
                // First group by game type
                if (a.gameType !== b.gameType) {
                    return a.gameType === 'coc' ? -1 : 1;
                }
                // Then sort by index
                return a.index - b.index;
            });
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        if (!$authLoading) {
            if ($user?.is_admin) {
                loadClans();
            } else {
                error = 'Administrator-Zutritt verweigert.';
                loading = false;
            }
        }
    });

    $: if (!$authLoading && !allClans.length && !error && loading) {
        if ($user?.is_admin) {
            loadClans();
        } else {
            error = 'Administrator-Zutritt verweigert.';
            loading = false;
        }
    }

    function navigateToClan(clan: Clan) {
        const type = clan.gameType || 'coc';
        dispatch('navigate', `${type}/clan/${clan.tag.replace('#', '')}`);
    }

    $: gruppen = [
        { name: 'Clash of Clans', clans: cocClans },
        { name: 'Clash Royale', clans: crClans },
    ].filter((g) => g.clans.length > 0);
</script>

<section class="seitenkopf">
    <h1 class="d">Alle <span class="eis">Clans</span></h1>
    <p class="neben">Admin-Ansicht: jeder Clan der LOST Family, in beiden Spielen.</p>
</section>

{#if loading}
    <section class="abschnitt">
        <p class="hinweis" role="status">Clans werden geladen …</p>
    </section>
{:else if error}
    <section class="abschnitt" in:fade>
        {#if error === 'Administrator-Zutritt verweigert.'}
            <h2 class="d">Zutritt verweigert</h2>
            <p class="leise sperr-text">
                Du benötigst Administrator-Rechte, um auf diese Seite zuzugreifen.
            </p>
            <div class="aktionen">
                <button class="knopf" on:click={() => dispatch('navigate', 'home')}>
                    Zur Startseite
                </button>
                <button class="knopf zweit" on:click={() => dispatch('navigate', 'clans')}>
                    Zu den Clans
                </button>
            </div>
        {:else}
            <p class="fehler" role="alert">{error}</p>
            <button class="knopf" on:click={loadClans}>Erneut versuchen</button>
        {/if}
    </section>
{:else}
    <section class="abschnitt">
        {#if gruppen.length === 0}
            <p class="hinweis">Keine Clans gefunden.</p>
        {/if}
        {#each gruppen as g}
            <div class="abschnitt-kopf gk">
                <h2 class="d">{g.name}</h2>
                <span class="mono leise">{g.clans.length} Clans</span>
            </div>
            <div class="liste gl">
                {#each g.clans as clan}
                    <button
                        class="zeile clan"
                        on:click={() => navigateToClan(clan)}
                        style="--clan-color: {getClanColor(clan.nameDB, clan.index)}"
                    >
                        <span class="wappen">
                            {#if getClanBadgeUrl(clan)}
                                <img src={getClanBadgeUrl(clan)} alt="" />
                            {:else}
                                <span class="platzhalter">{(clan.nameDB || 'C').charAt(0)}</span>
                            {/if}
                        </span>
                        <span class="info">
                            <span class="name">{clan.nameDB || clan.tag}</span>
                            <span class="mono leise">{clan.tag}</span>
                        </span>
                        <span class="mono leise nr">#{clan.index}</span>
                        <span class="pf" aria-hidden="true">→</span>
                    </button>
                {/each}
            </div>
        {/each}
    </section>
{/if}

<style>
    .sperr-text { max-width: 48ch; margin: 16px 0 24px; }
    .aktionen { display: flex; flex-wrap: wrap; gap: 12px; }
    .gk { margin-bottom: 16px; }
    .gk h2 { font-size: var(--t-xl); letter-spacing: -0.02em; }
    .gl { margin-bottom: 48px; }
    .gl:last-child { margin-bottom: 0; }
    .zeile.clan {
        width: calc(100% + 24px);
        grid-template-columns: 44px minmax(0, 1fr) auto 20px;
        gap: 16px;
        min-height: 64px;
        text-align: left;
        cursor: pointer;
        border-radius: 0;
        position: relative;
        padding-left: 16px;
    }
    .zeile.clan::before {
        content: '';
        position: absolute;
        left: 0;
        top: 16px;
        bottom: 16px;
        width: 3px;
        border-radius: 2px;
        background: var(--clan-color);
    }
    .zeile.clan:hover { background: rgba(255, 255, 255, 0.04); }
    .zeile.clan:hover .pf { color: var(--akzent); }
    .wappen { width: 44px; height: 44px; display: flex; align-items: center; justify-content: center; }
    .wappen img { width: 44px; height: 44px; object-fit: contain; }
    .platzhalter {
        width: 44px; height: 44px; border-radius: 50%;
        display: flex; align-items: center; justify-content: center;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        font-weight: 600;
    }
    .info { display: flex; flex-direction: column; min-width: 0; }
    .name { font-size: var(--t-l); font-weight: 600; letter-spacing: -0.01em; overflow-wrap: anywhere; }
    .pf { color: var(--leise); }
    @media (max-width: 640px) {
        .nr { display: none; }
        .zeile.clan { grid-template-columns: 44px minmax(0, 1fr) 20px; }
    }
</style>
