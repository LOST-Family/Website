<script context="module" lang="ts">
    interface DiscordCache {
        data: any;
        serverIcon: string | null;
        inviteUrl: string | null;
        totalMembers: number | null;
        timestamp: number;
    }
    const discordCache = new Map<string, DiscordCache>();
    const CACHE_DURATION = 1000 * 60 * 5; // 5 minutes cache
</script>

<script lang="ts">
    import { onMount } from 'svelte';

    export let guildId: string;
    export let inviteCode: string | null = null;
    export let fallbackIcon: string | null = null;
    export let theme: 'dark' | 'light' = 'dark';
    export let totalMembers: number | null = null;

    interface DiscordData {
        name: string;
        instant_invite: string | null;
        presence_count: number;
    }

    let data: DiscordData | null = null;
    let serverIcon: string | null = null;
    let inviteUrl: string | null = null;
    let loading = true;
    let error = false;

    let localTotalMembers = totalMembers;
    $: if (totalMembers !== null) localTotalMembers = totalMembers;

    onMount(async () => {
        const cached = discordCache.get(guildId);
        if (cached && Date.now() - cached.timestamp < CACHE_DURATION) {
            data = cached.data;
            serverIcon = cached.serverIcon;
            inviteUrl = cached.inviteUrl;
            if (localTotalMembers === null)
                localTotalMembers = cached.totalMembers;
            loading = false;
            return;
        }

        try {
            const widgetPromise = fetch(
                `https://discord.com/api/guilds/${guildId}/widget.json`
            ).then((res) => {
                if (!res.ok) throw new Error('Failed to fetch widget');
                return res.json();
            });

            let invitePromise: Promise<any> | null = null;
            if (inviteCode) {
                invitePromise = fetch(
                    `https://discord.com/api/v10/invites/${inviteCode}?with_counts=true`
                ).then((res) => (res.ok ? res.json() : null));
            }

            data = await widgetPromise;
            inviteUrl =
                data?.instant_invite ??
                (inviteCode ? `https://discord.gg/${inviteCode}` : null);

            let code = inviteCode || inviteUrl?.split('/').pop();

            if (code && localTotalMembers === null) {
                if (!invitePromise) {
                    invitePromise = fetch(
                        `https://discord.com/api/v10/invites/${code}?with_counts=true`
                    ).then((res) => (res.ok ? res.json() : null));
                }

                const inviteData = await invitePromise;
                if (inviteData) {
                    localTotalMembers = inviteData.approximate_member_count;
                    if (inviteData.guild?.icon) {
                        serverIcon = `https://cdn.discordapp.com/icons/${guildId}/${inviteData.guild.icon}.png?size=128`;
                    }
                    if (!inviteUrl) inviteUrl = `https://discord.gg/${code}`;
                }
            }

            discordCache.set(guildId, {
                data,
                serverIcon,
                inviteUrl,
                totalMembers: localTotalMembers,
                timestamp: Date.now(),
            });
        } catch (e) {
            console.error(`Discord fetch failed for ${guildId}:`, e);
            error = true;
        } finally {
            loading = false;
        }
    });

    $: icon = serverIcon || fallbackIcon;
</script>

<div class="server" class:laedt={loading}>
    {#if loading}
        <div class="platzhalter" aria-hidden="true"></div>
        <span class="unter">Lädt …</span>
    {:else if error || !data}
        <div class="platzhalter" aria-hidden="true"></div>
        <span class="unter">Server nicht erreichbar.</span>
    {:else}
        {#if icon}
            <img src={icon} alt="" width="44" height="44" />
        {:else}
            <div class="platzhalter" aria-hidden="true"></div>
        {/if}
        <div class="text">
            <div class="name">{data.name}</div>
            <div class="unter">
                {#if localTotalMembers}<span class="mono">{localTotalMembers.toLocaleString('de-DE')}</span> Mitglieder ·
                {/if}<span class="mono">{data.presence_count}</span> online
            </div>
        </div>
        {#if inviteUrl}
            <a
                class="knopf zweit klein"
                href={inviteUrl}
                target="_blank"
                rel="noopener noreferrer">Beitreten</a
            >
        {:else}
            <span class="unter">Beitritt nach Bewerbung</span>
        {/if}
    {/if}
</div>

<style>
    .server {
        display: grid;
        grid-template-columns: 44px minmax(0, 1fr) auto;
        gap: 20px;
        align-items: center;
        padding: 16px 0;
        border-bottom: 1px solid var(--linie);
    }
    .server.laedt,
    .server:has(.platzhalter) {
        grid-template-columns: 44px minmax(0, 1fr);
    }
    img,
    .platzhalter {
        width: 44px;
        height: 44px;
        border-radius: 50%;
        object-fit: cover;
    }
    .platzhalter {
        background: var(--fl);
    }
    .name {
        font-size: var(--t-xl);
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.1;
    }
    .unter {
        color: var(--leise);
        font-size: var(--t-s);
    }
    .unter .mono {
        color: var(--text);
    }
    @media (max-width: 900px) {
        .server {
            grid-template-columns: 44px minmax(0, 1fr);
            gap: 12px 16px;
        }
        .server > :global(:last-child:not(.text)) {
            grid-column: 2;
            justify-self: start;
        }
        .name {
            font-size: 1.25rem;
        }
    }
</style>
