<script lang="ts">
  let {
    lanes,
    selected,
    onSelect,
  }: {
    lanes: readonly { id: string; label: string }[];
    selected: string;
    onSelect: (id: string) => void;
  } = $props();
</script>

<div class="lanes" role="tablist">
  {#each lanes as tab (tab.id)}
    <button
      type="button"
      role="tab"
      aria-label={tab.label}
      title={tab.label}
      aria-selected={selected === tab.id}
      class:selected={selected === tab.id}
      onclick={() => onSelect(tab.id)}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        {#if tab.id === "top"}
          <path fill="currentColor" d="m19 3-4 4H7v8l-4 4V3z" />
          <path fill="currentColor" opacity=".35" d="m5 21 4-4h8V9l4-4v16z" />
          <path fill="currentColor" opacity=".35" d="M10 10h4v4h-4z" />
        {:else if tab.id === "jungle"}
          <path fill="currentColor" d="M5.14 2c1.58 1.21 5.58 5.023 6.976 9.953s0 10.047 0 10.047c-2.749-3.164-5.893-5.2-6.18-5.382l-.02-.013C5.45 13.814 3 8.79 3 8.79c3.536.867 4.93 4.279 4.93 4.279C7.558 8.698 5.14 2 5.14 2m14.976 5.907s-1.243 2.471-1.814 4.604c-.235.878-.285 2.2-.29 3.058v.282c.003.347.01.568.01.568s-1.738 2.397-3.38 3.678a27.5 27.5 0 0 0-.208-5.334c.928-2.023 2.846-5.454 5.682-6.856m-2.124-5.331s-2.325 3.052-2.836 6.029c-.11.636-.201 1.194-.284 1.695-.379.584-.73 1.166-1.05 1.733-.033-.125-.06-.25-.095-.375a21 21 0 0 0-1.16-3.08c.053-.146.103-.29.17-.438 0 0 1.814-3.78 5.255-5.564" />
        {:else if tab.id === "mid"}
          <path fill="currentColor" opacity=".35" d="m15 3-4 4H7v4l-4 4V3zM9 21l4-4h4v-4l4-4v12z" />
          <path fill="currentColor" d="M18 3h3v3L6 21H3v-3z" />
        {:else if tab.id === "adc"}
          <path fill="currentColor" opacity=".35" d="m19 3-4 4H7v8l-4 4V3z" />
          <path fill="currentColor" d="m5 21 4-4h8V9l4-4v16z" />
          <path fill="currentColor" opacity=".35" d="M10 10h4v4h-4z" />
        {:else}
          <path fill="currentColor" d="M12.833 10.833 14.5 17.53v.804L12.833 20h-1.666L9.5 18.333v-.804l1.667-6.696zM7 7.5 9.5 10l-1.667 4.167-2.5-2.5L6.167 10h-2.5L2 7.5zm15 0L20.333 10h-2.5l.834 1.667-2.5 2.5L14.5 10 17 7.5zM13.743 5l.757.833v.834l-1.667 2.5h-1.666L9.5 6.667v-.834L10.257 5z" />
        {/if}
      </svg>
    </button>
  {/each}
</div>

<style>
  .lanes {
    display: flex;
    gap: 6px;
    flex: none;
  }

  button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
    color: #9aa4af;
    cursor: pointer;
  }

  svg {
    width: 20px;
    height: 20px;
  }

  button.selected {
    border-color: #6d5efc;
    background: #6d5efc;
    color: #fff;
  }
</style>
