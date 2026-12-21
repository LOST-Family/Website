<script lang="ts">
    import { onMount } from 'svelte';
    import {
        user,
        realUser,
        loading,
        login,
        fetchUser,
        userOverride,
    } from './lib/auth';
    import type { GameType } from './lib/auth';
    import { ladeTicketGuilds } from './lib/tickets';

    // Components
    import Kopf from './lib/Kopf.svelte';
    import Start from './lib/Start.svelte';
    import ClansPage from './lib/ClansPage.svelte';
    import MyClansPage from './lib/MyClansPage.svelte';
    import AllClansAdminPage from './lib/AllClansAdminPage.svelte';
    import ProfilePage from './lib/ProfilePage.svelte';
    import AdminPage from './lib/AdminPage.svelte';
    import TicketsPage from './lib/TicketsPage.svelte';
    import CWLPage from './lib/CWLPage.svelte';
    import AufstellungPage from './lib/AufstellungPage.svelte';
    import Fuss from './lib/Fuss.svelte';
    import Skelett from './lib/Skelett.svelte';
    import Tuerschild from './lib/heim/arbeit-tuerschild.svelte';
    import Schluesselbrett from './lib/heim/arbeit-schluesselbrett.svelte';
    // Vereinsheim-Stil für alle Seiten (Holz, Vollkorn, Messing) und die gemeinsamen Materialien
    import './lib/heim/heim.css';
    import './lib/heim/bausteine.css';

    // Das neue Design ist nur dunkel (DESIGN.md #14 „hell nein“); die Seiten
    // bekommen theme weiterhin, bis jede umgestellt ist.
    const theme: 'dark' | 'light' = 'dark';
    let currentPath = window.location.pathname;
    let lastClansPath =
        currentPath === '/my-clans'
            ? '/my-clans'
            : currentPath === '/cr/clans'
              ? '/cr/clans'
              : currentPath === '/bs/clans'
                ? '/bs/clans'
                : currentPath === '/admin/clans'
                  ? '/admin/clans'
                  : '/coc/clans';

    const apiBaseUrl =
        import.meta.env.VITE_API_BASE_URL !== undefined
            ? import.meta.env.VITE_API_BASE_URL
            : 'http://localhost:8888';

    // Seitentitel je Ansicht (die statischen Seiten heißen „Minecraft · LOST Family“ usw.; die Svelte-Seiten
    // hießen bisher alle nur „LOST Family“ – Tabs und Verlauf waren nicht zu unterscheiden).
    const TITEL: Record<string, string> = {
        '/coc/clans': 'Clans', '/cr/clans': 'Clash-Royale-Clans', '/bs/clans': 'Brawl-Stars-Clubs',
        '/coc/cwl': 'CWL', '/coc/aufstellung': 'CWL-Aufstellung', '/my-clans': 'Deine Clans',
        '/account': 'Verknüpfte Accounts', '/tickets': 'Tickets', '/admin': 'Admin', '/admin/clans': 'Alle Clans',
    };
    function titelFuer(pfad: string): string | null {
        if (pfad === '/' || pfad === '') return null;
        if (TITEL[pfad]) return TITEL[pfad];
        if (/^\/(coc|cr|bs)\/clan\/|^\/clan\//.test(pfad)) return pfad.startsWith('/bs/') ? 'Club' : 'Clan';
        if (pfad.startsWith('/profile/')) return 'Profil';
        return 'Seite nicht gefunden';
    }
    $: {
        const t = titelFuer(currentPath);
        document.title = t ? `${t} · LOST Family` : 'LOST Family';
        // Unbekannte Adressen nicht indexieren (<svelte:head> darf nicht in einem {#if} stehen)
        let robots = document.head.querySelector<HTMLMetaElement>('meta[name="robots"][data-spa]');
        if (t === 'Seite nicht gefunden') {
            if (!robots) {
                robots = document.createElement('meta');
                robots.name = 'robots';
                robots.content = 'noindex';
                robots.dataset.spa = '';
                document.head.append(robots);
            }
        } else robots?.remove();
    }

    function zurStart(e: MouseEvent) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        handleNavigate(new CustomEvent('navigate', { detail: 'home' }));
    }

    $: aktiv = /^\/(coc|cr|bs)\/(clans|clan\/)|^\/clan\//.test(currentPath)
        ? 'clans'
        : currentPath === '/coc/cwl' || currentPath === '/coc/aufstellung'
          ? 'cwl'
          : '';

    onMount(() => {
        fetchUser();
        checkOverrides();
        // Einmal je Sitzung: auf welchen Discord-Servern darf dieser Nutzer
        // Tickets sehen? Davon haengt ab, ob die Navigation den Eintrag zeigt.
        ladeTicketGuilds(apiBaseUrl);

        // Simple SPA routing
        const handlePopState = () => {
            currentPath = window.location.pathname;
            checkOverrides();
        };

        window.addEventListener('popstate', handlePopState);
        return () => window.removeEventListener('popstate', handlePopState);
    });

    function checkOverrides() {
        const params = new URLSearchParams(window.location.search);
        const viewAsRole = params.get('view_as_role');
        const viewAsAdmin = params.get('view_as_admin');

        if (viewAsRole !== null || viewAsAdmin !== null) {
            userOverride.set({
                highest_role: viewAsRole,
                is_admin:
                    viewAsAdmin === 'false'
                        ? false
                        : viewAsAdmin === 'true'
                          ? true
                          : undefined,
            });
        } else {
            userOverride.set(null);
        }
    }

    function handleNavigate(event: CustomEvent<string>) {
        const newPath = event.detail === 'home' ? '/' : `/${event.detail}`;

        // Track the last clans list page visited
        if (
            newPath === '/coc/clans' ||
            newPath === '/cr/clans' ||
            newPath === '/bs/clans' ||
            newPath === '/my-clans' ||
            newPath === '/admin/clans'
        ) {
            lastClansPath = newPath;
        }

        if (currentPath !== newPath) {
            const fullPath = newPath + window.location.search;
            window.history.pushState({}, '', fullPath);
            currentPath = newPath;
            window.scrollTo({ top: 0, behavior: 'smooth' });
        }
    }
</script>

{#snippet anmeldungNoetig()}
    <section class="hm-seite anmeldung">
        <div class="anmeldung-text">
            <h1 class="hm-titel mittel">Erst anmelden</h1>
            <p>Clan-Details und Mitgliederlisten sieht nur, wer mit Discord angemeldet ist.</p>
            <button type="button" class="knopf" on:click={login}>Mit Discord anmelden</button>
        </div>
        <Tuerschild />
    </section>
{/snippet}

<Kopf aktiv={aktiv} on:navigate={handleNavigate} />

    {#if $realUser?.is_admin && $userOverride}
        <div class="override-banner" role="status">
            <span>
                Ansicht als <strong>{$user?.highest_role || 'Member'}</strong>, Adminrechte
                <strong>{$user?.is_admin ? 'an' : 'aus'}</strong>.
            </span>
            <button
                type="button"
                on:click={() => {
                    window.location.search = '';
                    window.location.reload();
                }}
            >
                Zurücksetzen
            </button>
        </div>
    {/if}

    <main>
        {#if currentPath === '/' || currentPath === ''}
            <Start {apiBaseUrl} on:navigate={handleNavigate} />
        {:else if currentPath === '/coc/cwl'}
            <CWLPage {theme} {apiBaseUrl} />
        {:else if currentPath === '/coc/aufstellung'}
            <AufstellungPage {apiBaseUrl} />
        {:else if currentPath === '/coc/clans'}
            <ClansPage
                {theme}
                {apiBaseUrl}
                gameType="coc"
                on:navigate={handleNavigate}
            />
        {:else if currentPath === '/cr/clans'}
            <ClansPage
                {theme}
                {apiBaseUrl}
                gameType="cr"
                on:navigate={handleNavigate}
            />
        {:else if currentPath === '/bs/clans'}
            <ClansPage
                {theme}
                {apiBaseUrl}
                gameType="bs"
                on:navigate={handleNavigate}
            />
        {:else if currentPath === '/my-clans'}
            <MyClansPage {theme} {apiBaseUrl} on:navigate={handleNavigate} />
        {:else if currentPath === '/account'}
            <ProfilePage {theme} {apiBaseUrl} />
        {:else if currentPath.startsWith('/profile/')}
            <ProfilePage
                {theme}
                {apiBaseUrl}
                viewUserId={currentPath.split('/').pop()}
            />
        {:else if currentPath === '/tickets'}
            <TicketsPage {theme} {apiBaseUrl} />
        {:else if currentPath === '/admin'}
            <AdminPage {theme} {apiBaseUrl} />
        {:else if currentPath === '/admin/clans'}
            <AllClansAdminPage
                {theme}
                {apiBaseUrl}
                on:navigate={handleNavigate}
            />
        {:else if currentPath.startsWith('/coc/clan/')}
            {#if $loading}
                <Skelett art="kopf" titel="Clan wird geladen" /><div class="sk-rand"><Skelett anzahl={8} titel="Mitglieder werden geladen" /></div>
            {:else if !$user}
                {@render anmeldungNoetig()}
            {:else}
                <ClansPage
                    {theme}
                    {apiBaseUrl}
                    gameType="coc"
                    clanTag={'#' + currentPath.split('/')[3]}
                    backPath={lastClansPath}
                    on:navigate={handleNavigate}
                />
            {/if}
        <!-- Clash Royale und Brawl Stars teilen sich diesen Zweig: die
             Anmelde-Aufforderung ist dieselbe, nur das Spiel unterscheidet
             sich. Ein dritter Abzug davon waere nur eine weitere Stelle zum
             Auseinanderlaufen. -->
        {:else if currentPath.startsWith('/cr/clan/') || currentPath.startsWith('/bs/clan/')}
            {#if $loading}
                <Skelett art="kopf" titel="Clan wird geladen" /><div class="sk-rand"><Skelett anzahl={8} titel="Mitglieder werden geladen" /></div>
            {:else if !$user}
                {@render anmeldungNoetig()}
            {:else}
                <ClansPage
                    {theme}
                    {apiBaseUrl}
                    gameType={currentPath.startsWith('/bs/') ? 'bs' : 'cr'}
                    clanTag={'#' + currentPath.split('/')[3]}
                    backPath={lastClansPath}
                    on:navigate={handleNavigate}
                />
            {/if}
        {:else if currentPath.startsWith('/clan/')}
            <!-- Legacy route - redirect to CoC -->
            {#if $loading}
                <Skelett art="kopf" titel="Clan wird geladen" /><div class="sk-rand"><Skelett anzahl={8} titel="Mitglieder werden geladen" /></div>
            {:else if !$user}
                {@render anmeldungNoetig()}
            {:else}
                <ClansPage
                    {theme}
                    {apiBaseUrl}
                    gameType="coc"
                    clanTag={'#' + currentPath.split('/')[2]}
                    backPath={lastClansPath}
                    on:navigate={handleNavigate}
                />
            {/if}
        {:else}
            <!-- Unbekannte Adresse: vorher blieb die Seite leer (Seitencheck 10.12.2026). Den Status 200 setzt
                 der SPA-Rückfall von nginx; das noindex oben hält solche Adressen wenigstens aus Suchmaschinen. -->
            <section class="hm-seite anmeldung">
                <div class="anmeldung-text">
                    <h1 class="hm-titel mittel">Seite nicht gefunden</h1>
                    <p>Unter dieser Adresse hängt nichts. Vielleicht hat sich ein Tippfehler eingeschlichen, oder die Seite ist umgezogen.</p>
                    <a class="knopf" href="/" on:click={zurStart}>Zur Startseite</a>
                </div>
                <Schluesselbrett pfad={currentPath} />
            </section>
        {/if}

    </main>
<Fuss />

<style>
    .sk-rand { padding: 24px var(--rand) 0; }
    /* Hinweisseiten (Erst anmelden, nicht gefunden): Text links, ruhiges Bild rechts; am Handy darunter */
    .anmeldung {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        align-items: center;
        gap: 48px 64px;
        padding-top: 96px;
        padding-bottom: 96px;
    }
    .anmeldung-text { max-width: 620px; }
    .anmeldung h1 { margin-bottom: 24px; }
    .anmeldung p { color: #e0d5c0; font-size: var(--h-m); margin-bottom: 32px; max-width: 46ch; text-wrap: pretty; }
    @media (max-width: 860px) {
        .anmeldung { grid-template-columns: minmax(0, 1fr); padding-top: 48px; padding-bottom: 64px; }
        .anmeldung > :global(:last-child) { justify-self: center; }
    }
    /* Admin-Ansicht als andere Rolle: schmale Leiste im Holz, Wort statt Farbe */
    .override-banner {
        display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap;
        padding: 8px max(var(--rand), calc((100% - 1360px) / 2 + var(--rand)));
        border-bottom: 1px solid var(--linie);
        background: var(--messing-grund);
        color: #e0d5c0; font-size: var(--h-s);
    }
    .override-banner strong { color: var(--text); font-weight: 700; }
    .override-banner button {
        min-height: 44px; padding: 0 16px; border-radius: 999px;
        color: var(--akzent); font-weight: 700; white-space: nowrap;
        box-shadow: inset 0 0 0 1px rgb(226 181 88 / 0.45);
    }
    .override-banner button:hover { color: var(--akzent-hell); box-shadow: inset 0 0 0 1px var(--akzent); }
</style>
