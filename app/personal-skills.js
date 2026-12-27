(() => {
  'use strict';

  function installStyle() {
    if (document.getElementById('ctw-personal-skills-style')) return;
    const style = document.createElement('style');
    style.id = 'ctw-personal-skills-style';
    style.textContent = `
.ctw-personal-skills{display:grid;grid-template-columns:minmax(0,1fr);gap:6px;min-width:0}
.ctw-personal-skills .ps-head{display:flex;align-items:center;gap:7px}
.ctw-personal-skills .ps-head strong{font-size:14px;color:var(--gold)}
.ctw-personal-skills .ps-count{margin-right:auto;color:var(--sub);font-size:12px}
.ctw-personal-skills .ps-row{display:grid;grid-template-columns:16px minmax(0,1fr) minmax(0,1fr) auto;align-items:center;gap:7px}
.ctw-personal-skills .ps-index{text-align:center;color:var(--muted);font-size:12px}
.ctw-personal-skills :is(input,select,.btn){margin:0;min-width:0;height:31px;padding:0 8px;outline-offset:1px}
.ctw-personal-skills :is(input,select){width:100%;font-size:13px}
.ctw-personal-skills .ps-head .btn{height:26px}
.ctw-personal-skills input:disabled{opacity:.65}
.ctw-personal-skills select:disabled,.ctw-personal-skills .ps-empty{color:var(--muted)}
.ctw-personal-skills option:enabled{color:var(--text);background:var(--field)}
.ctw-personal-skills [aria-invalid=true]{border-color:var(--red)}
.ctw-personal-skills .ps-note{font-size:12px;line-height:1.5;color:var(--muted)}
.ctw-personal-skills .ps-note.ps-error{color:var(--red)}`;
    document.head.append(style);
  }

  function mount(host, {catalog, initial = [], mode, limit, onChange}) {
    if (mode !== 'spawn' && mode !== 'edit') throw Error('请选择生成或编辑模式。');
    if (!Array.isArray(initial) || initial.length > 3) throw Error('个人技能最多可选 3 项。');
    if (!Array.isArray(catalog)) throw Error('无法读取个人技能目录。');
    const choices = new Map();
    for (const entry of catalog) {
      const {id, name} = entry ?? {};
      const key = String(id ?? '');
      if (!key || !name || choices.has(key)) throw Error('技能目录缺少编号、名称或包含重复编号。');
      choices.set(key, {id, name});
    }
    // 快照与调用方分离，不对已有技能的数值做显示舍入。
    const original = initial.map(entry => {
      const {id, value} = entry ?? {};
      const key = String(id ?? '');
      if (!choices.has(key)) throw Error('原有技能不在目录中，请核对技能列表。');
      return {key, text: String(value ?? '')};
    });

    installStyle();
    const root = document.createElement('section');
    root.className = 'ctw-personal-skills';
    root.setAttribute('aria-label', '个人技能');
    root.innerHTML = `
      <div class="ps-head">
        <strong>个人技能</strong><span class="ps-count"></span>
        <button type="button" class="btn small ps-clear">清空</button>
        ${mode === 'edit' ? '<button type="button" class="btn small soft ps-reset">还原</button>' : ''}
      </div>
      ${[0, 1, 2].map(i => `
        <div class="ps-row">
          <span class="ps-index" aria-hidden="true">${i + 1}</span>
          <select data-skill-slot="${i}" aria-label="第 ${i + 1} 格技能">
            <option value="">选择技能</option>
          </select>
          <input data-slot-value="${i}" aria-label="第 ${i + 1} 格技能数值" placeholder="数值"
                 type="number" required step="any" min="0" max="100000" inputmode="decimal">
          <button type="button" class="btn small" data-slot-clear="${i}" aria-label="清除第 ${i + 1} 格技能">清除</button>
        </div>`).join('')}
      <div class="ps-note" role="status"></div>`;

    const count = root.querySelector('.ps-count');
    const note = root.querySelector('.ps-note');
    const clearAll = root.querySelector('.ps-clear');
    const restore = root.querySelector('.ps-reset');
    let busy = false;
    const slots = Array.from(root.querySelectorAll('.ps-row'), row => {
      const select = row.querySelector('select');
      const input = row.querySelector('input');
      const clear = row.querySelector('button');
      for (const [key, skill] of choices) select.add(new Option(skill.name, key));
      function changeSkill() {
        // 只在空格首次选中技能时填默认值。换技能保留原值、零值和正在修改的输入。
        if (!select.value) input.value = '';
        else if (input.disabled) input.value = '10';
        changed();
      }
      select.onchange = changeSkill;
      input.oninput = changed;
      clear.onclick = () => {
        select.value = '';
        changeSkill();
        select.focus();
      };
      return {select, input, clear};
    });

    function read() {
      const keys = slots.map(slot => slot.select.value);
      const items = [];
      let error = '';
      const rows = slots.map(({select, input}, i) => {
        const key = keys[i];
        const unknown = select.selectedIndex < 0 || (!!key && !choices.has(key));
        const duplicate = !!key && keys.indexOf(key) !== i;
        // 空输入的 valueAsNumber 为 NaN，不能用 Number('') 把空值当成 0。
        const value = input.valueAsNumber;
        const invalid = !!key && (!Number.isFinite(value) || value < 0 || value > 100000);
        if (unknown) error ||= `第 ${i + 1} 格技能不在目录中，请重新选择。`;
        if (duplicate) error ||= `第 ${i + 1} 格技能重复，请选择其他技能。`;
        if (invalid) error ||= `第 ${i + 1} 格请输入 0～100000 的技能数值，可填小数。`;
        if (key && !unknown) items.push({id: choices.get(key).id, value});
        return {key, invalidSkill: unknown || duplicate, invalid};
      });
      return {rows, items, error};
    }

    function render() {
      const {rows, items, error} = read();
      const selected = new Set(rows.map(row => row.key).filter(Boolean));
      slots.forEach(({select, input, clear}, i) => {
        const {key, invalidSkill, invalid} = rows[i];
        select.disabled = busy;
        input.disabled = clear.disabled = busy || !key;
        select.classList.toggle('ps-empty', !key);
        select.setAttribute('aria-invalid', String(invalidSkill));
        input.setAttribute('aria-invalid', String(invalid));
        for (const option of select.options) {
          option.disabled = option.value !== key && selected.has(option.value);
        }
      });

      const total = items.length;
      const knownLimit = Number.isInteger(limit) && limit >= 0 && limit <= 3;
      count.textContent = knownLimit ? `${total} / ${limit}` : `已选 ${total} 项`;
      clearAll.disabled = busy || !total;
      if (restore) restore.disabled = busy || slots.every(({select, input}, i) =>
        select.value === (original[i]?.key ?? '') && input.value === (original[i]?.text ?? ''));
      let hint = '数值范围为 0～100000，可填小数。';
      if (mode === 'spawn') {
        if (!total) hint = '全部留空时由游戏随机分配技能。';
        else if (!knownLimit || total <= limit) hint = `只分配所选的 ${total} 项技能。${hint}`;
      } else if (!total && original.length) {
        hint = '将清空这位居民的个人技能，可点「还原」恢复。';
      }
      note.classList.toggle('ps-error', !!error);
      const message = error || hint;
      if (note.textContent !== message) note.textContent = message;
    }

    function changed() {
      render();
      onChange?.();
    }

    function fill(entries) {
      slots.forEach(({select, input}, i) => {
        select.value = entries[i]?.key ?? '';
        input.value = entries[i]?.text ?? '';
      });
    }

    function reset() {
      fill(original);
      changed();
    }

    clearAll.onclick = () => {
      fill([]);
      changed();
    };
    if (restore) restore.onclick = reset;
    fill(original);
    render();
    host.replaceChildren(root);
    return {
      values() {
        const {items, error} = read();
        if (error) throw Error(error);
        return items;
      },
      setBusy(value) {
        busy = !!value;
        render();
      },
      reset,
      isValid: () => !read().error,
    };
  }

  window.CTWPersonalSkills = {mount};
})();
