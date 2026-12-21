<script lang="ts">
    import Skelett from './Skelett.svelte';
    import { onMount, createEventDispatcher } from 'svelte';
    import { user, loading as authLoading } from './auth';
    import { getClanBadgeUrl } from './clanDisplay';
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

<div class="hm-seite ar-flaeche">
    <section class="hm-kopf ar-kopf">
        <h1 class="hm-titel mittel">Alle Clans</h1>
        <p class="hm-satz">
            Admin-Ansicht: jeder Clan der LOST Family,
            {#if !loading && !error}<b>{cocClans.length}</b> in Clash of Clans und <b>{crClans.length}</b> in Clash Royale.{:else}<span class="ar-platz"></span> in Clash of Clans und <span class="ar-platz"></span> in Clash Royale.{/if}
        </p>
    </section>

{#if loading}
    <div class="gruppen">
        {#each [9, 3] as n}
            <section class="hm-brett"><div class="sk-titel skelett" aria-hidden="true"><span class="sk"></span></div><Skelett anzahl={n} titel="Clans werden geladen" /></section>
        {/each}
    </div>
{:else if error}
    <section class="hm-brett">
        {#if error === 'Administrator-Zutritt verweigert.'}
            <h2 class="hm-zwischen">Zutritt verweigert</h2>
            <p class="hm-leer sperr-text">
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
    {#if gruppen.length === 0}
        <p class="hm-leer">Keine Clans gefunden. Die Liste kommt aus den Bots; läuft einer nicht, bleibt sie leer.</p>
    {/if}
    <div class="gruppen">
        {#each gruppen as g}
            <section class="hm-brett">
                <div class="ar-brett-kopf">
                    <h2 class="hm-zwischen">{g.name}</h2>
                    <span>{g.clans.length} Clans</span>
                </div>
                <ul class="hm-liste">
                    {#each g.clans as clan}
                        <li>
                            <button class="clan" on:click={() => navigateToClan(clan)}>
                                <span class="wappen">
                                    {#if getClanBadgeUrl(clan)}
                                        <img src={getClanBadgeUrl(clan)} alt="" width="40" height="40" />
                                    {:else}
                                        <span class="platzhalter">{(clan.nameDB || 'C').charAt(0)}</span>
                                    {/if}
                                </span>
                                <span class="info">
                                    <span class="name">{clan.nameDB || clan.tag}</span>
                                    <span class="mono">{clan.tag}</span>
                                </span>
                                <span class="nr ar-zahl">Nr. {clan.index}</span>
                                <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round" /></svg>
                            </button>
                        </li>
                    {/each}
                </ul>
            </section>
        {/each}
    </div>
{/if}
</div>

<style>
    .sperr-text { margin: 12px 0 24px; }
    .aktionen { display: flex; flex-wrap: wrap; gap: 12px; }
    .gruppen {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 440px), 1fr));
        gap: 24px;
        align-items: start;
    }
    .sk-titel .sk { height: 22px; width: 160px; margin: 4px 0 18px; }
    .clan {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr) auto 16px;
        gap: 16px;
        align-items: center;
        width: calc(100% + 16px);
        min-height: 64px;
        padding: 10px 8px;
        margin: 0 -8px;
        text-align: left;
        border-radius: var(--radius);
    }
    .clan:hover { background: rgb(242 233 216 / 0.04); }
    .clan:hover .pf { color: var(--akzent); }
    .wappen { width: 40px; height: 40px; display: flex; align-items: center; justify-content: center; }
    .wappen img { width: 40px; height: 40px; object-fit: contain; }
    .platzhalter {
        width: 40px; height: 40px; border-radius: 50%;
        display: flex; align-items: center; justify-content: center;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        font-weight: 700;
    }
    .info { display: flex; flex-direction: column; min-width: 0; }
    .name { font-size: var(--h-m); font-weight: 700; line-height: 1.2; overflow-wrap: anywhere; }
    .nr { color: var(--leise); font-size: var(--h-s); white-space: nowrap; }
    .pf { width: 16px; height: 16px; color: var(--leise); }
    @media (max-width: 640px) {
        .nr { display: none; }
        .clan { grid-template-columns: 40px minmax(0, 1fr) 16px; }
    }
    /* letzte Zeile auf dem Brett ohne Haarlinie (die Brettkante schließt ab) */
    .hm-liste > li:last-child { border-bottom: 0; }
</style>
