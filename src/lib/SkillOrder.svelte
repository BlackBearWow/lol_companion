<script lang="ts">
  import type { SkillTip } from "$lib/build";

  let { priority, skills = [] }: { priority: string[]; skills?: SkillTip[] } = $props();

  let tip = $state<{
    x: number;
    y: number;
    above: boolean;
    skill: SkillTip;
  } | null>(null);

  function show(event: MouseEvent, skill: SkillTip) {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const above = window.innerHeight - rect.bottom < 240;
    let x = rect.left;
    if (x + 340 > window.innerWidth - 12) {
      x = Math.max(12, window.innerWidth - 352);
    }
    tip = { x, y: above ? rect.top - 8 : rect.bottom + 8, above, skill };
  }

  function mark(letter: string): string {
    return letter.toLowerCase();
  }
</script>

{#each priority as letter, index (`${letter}-${index}`)}
  {#if index > 0}<span class="chevron">›</span>{/if}
  {@const skill = skills.find((item) => item.letter === letter)}
  {#if skill}
    <span class="skill" onmouseenter={(event) => show(event, skill)} onmouseleave={() => (tip = null)}>
      <img src={skill.imageUrl} alt={skill.name} width="32" height="32" />
      <i class={mark(letter)}>{letter}</i>
    </span>
  {:else}
    <span class="letter {mark(letter)}">{letter}</span>
  {/if}
{/each}
{#if tip}
  <div class="skill-tip" class:above={tip.above} style:left="{tip.x}px" style:top="{tip.y}px">
    <img src={tip.skill.imageUrl} alt="" width="36" height="36" />
    <div>
      <strong>{tip.skill.name}</strong>
      <em>{tip.skill.letter}</em>
      {#if tip.skill.description}
        <p>{@html tip.skill.description}</p>
      {/if}
      {#if tip.skill.cost || tip.skill.cooldown}
        <dl>
          {#if tip.skill.cost}<div><dt>소모값</dt><dd>{tip.skill.cost}</dd></div>{/if}
          {#if tip.skill.cooldown}<div><dt>재사용 대기시간</dt><dd>{tip.skill.cooldown}</dd></div>{/if}
        </dl>
      {/if}
    </div>
  </div>
{/if}

<style>
  .chevron {
    color: #8d98a8;
  }

  .skill {
    position: relative;
    display: inline-block;
  }

  .skill img {
    display: block;
    border-radius: 6px;
  }

  .skill i,
  .letter {
    display: inline-grid;
    place-items: center;
    border-radius: 4px;
    color: white;
    font-size: 11px;
    font-style: normal;
    font-weight: 700;
  }

  .skill i {
    position: absolute;
    right: -4px;
    bottom: -4px;
    width: 16px;
    height: 16px;
    border: 1px solid #14181f;
  }

  .letter {
    width: 18px;
    height: 18px;
  }

  .q { background: #3d7ec2; }
  .w { background: #2f9e78; }
  .e { background: #c9922a; }
  .r { background: #8d4fd6; }

  .skill-tip {
    position: fixed;
    z-index: 40;
    display: flex;
    gap: 10px;
    width: 340px;
    padding: 12px;
    border: 1px solid #3a4556;
    border-radius: 10px;
    background: #171c24;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .skill-tip.above {
    transform: translateY(-100%);
  }

  .skill-tip img {
    flex: none;
    border-radius: 6px;
  }

  strong {
    display: block;
    color: #f4f1ea;
    font-size: 14px;
  }

  em {
    display: block;
    margin-top: 2px;
    color: #8d98a8;
    font-size: 12px;
    font-style: normal;
  }

  p {
    margin: 8px 0 0;
    color: #d5dbe3;
    font-size: 13px;
    line-height: 1.45;
  }

  p :global(strong) {
    display: inline;
    color: #ffffff;
    font-size: 13px;
  }

  p :global(.magic) { color: #9aa4ff; }
  p :global(.physical) { color: #e85d5d; }
  p :global(.true),
  p :global(.shield) { color: #ffffff; }
  p :global(.armor),
  p :global(.speed),
  p :global(.gold) { color: #f6ce4c; }
  p :global(.mr) { color: #84b0e1; }
  p :global(.health) { color: #00cfbc; }
  p :global(.mana) { color: #6aa6ff; }
  p :global(.keyword) { color: #f0e6d2; }

  dl {
    display: grid;
    gap: 4px;
    margin: 10px 0 0;
    padding: 8px;
    border-radius: 8px;
    background: #10151c;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }

  dt {
    color: #8d98a8;
    font-size: 12px;
  }

  dd {
    margin: 0;
    color: #f4f1ea;
    font-size: 12px;
  }
</style>
