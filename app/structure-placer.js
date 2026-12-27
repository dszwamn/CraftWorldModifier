'use strict';

window.CTWStructurePlacer = async function({
  dialog, escape, invoke, toast, map, mapViewport, mapPalette, current, canEdit,
  enableEdit, refresh, locate, catalog, filename, initialCell
}) {
  const {pid, signature, world_session, width, height} = map;
  const owner = {expected_pid:pid, expected_signature:signature, expected_world_session:world_session};
  const same = r => r?.pid === pid && r.signature === signature && r.world_session === world_session;
  const wrongOwner = r => r?.ok === true ? !same(r) :
    ['pid','signature','world_session'].some(k=>r?.[k] != null && r[k] !== owner['expected_'+k]);
  const count = n => Number.isSafeInteger(n) && n >= 0;
  const str = s => typeof s === 'string' && !!s.trim();
  const error = e => String(e?.message || e || '未返回原因');
  const inside = (x,y) => count(x) && count(y) && x < width && y < height;
  const validMap = m => m?.ok === true && same(m) && m.width === width && m.height === height &&
    count(width) && count(height) && width && height && m.front?.length === width*height && m.w2?.length === width*height;
  const live = () => validMap(map) && current() === true;
  const clamp = (n,a,b) => Math.max(a,Math.min(b,n));
  const colors = ['', '#ffbf60', '#42e3ce', '#bb9aff', '#ff5263'];
  const names = ['', '前景', '内层', '双层', '冲突'];
  const mask = c => (c[2] !== null ? 1 : 0) | (c[3] !== null ? 2 : 0);
  dialog('生成结构', `
    <div id="structure-placer">
      <div class="sp-body">
        <aside class="sp-library">
          <div class="sp-row"><strong>结构目录</strong><span data-place-count></span></div>
          <input type="search" data-place-search placeholder="名称、文件名或附属物" aria-label="搜索结构名称、文件名或附属物" autocomplete="off">
          <div class="sp-selectors">
            <select data-place-category aria-label="筛选分类"><option value="">全部分类</option></select>
            <select data-place-scope aria-label="按附属物和规模筛选"><option value="">全部结构</option></select>
          </div>
          <div data-place-list aria-label="结构模板"></div>
          <div class="sp-row sp-caption"><strong>实占预览</strong><span data-place-size></span></div>
          <div class="sp-sample"><canvas data-place-sample aria-label="结构实占图"></canvas><span>选择模板后显示</span></div>
          <div data-place-total></div>
        </aside>
        <div class="sp-main">
          <div class="sp-row sp-tools">
            <strong data-place-title>本局地图</strong>
            <label data-place-method-label hidden>方式 <select data-place-method aria-label="结构生成方式"><option value="layers">按层生成</option></select></label>
            <label>组合 <select data-place-variant disabled><option>—</option></select></label>
            <div class="sp-group">
              <button type="button" class="btn small" data-place-zoom-out aria-label="缩小">−</button>
              <span data-place-zoom>100%</span>
              <button type="button" class="btn small" data-place-zoom-in aria-label="放大">＋</button>
            </div>
            <button type="button" class="btn small" data-place-fit>适配</button>
            <button type="button" class="btn small" data-place-refresh>刷新地图</button>
          </div>
          <div class="sp-stage"><canvas tabindex="0" data-place-map aria-label="本局地图，点击选择左上角，方向键微调"></canvas></div>
          <div class="sp-row sp-key">
            ${names.slice(1).map((n,i)=>'<span style="--ink:'+colors[i+1]+'">'+n+'</span>').join('')}
            <span class="sp-dot">附属点</span><output data-place-hover></output>
          </div>
          <div class="sp-row sp-settings">
            <b>实占左上角</b>
            <label>X <input type="number" min="0" max="${width-1}" step="1" placeholder="列" data-place-x></label>
            <label>Y <input type="number" min="0" max="${height-1}" step="1" placeholder="行" data-place-y></label>
            <button type="button" class="btn small" data-place-clear>清空选点</button>
            <button type="button" class="btn small soft" data-place-empty hidden>找空地</button>
            <label class="sp-check"><input type="checkbox" data-place-overwrite>允许覆盖地形</label>
            <label class="sp-check" hidden><input type="checkbox" data-place-tiles-only>仅生成方块</label>
          </div>
          <div class="sp-feedback">
            <section data-place-attachments hidden>
              <div class="sp-row sp-impact">
                <span data-place-attachment-summary></span>
                <label class="sp-check" hidden><input type="checkbox" data-place-accept><span data-place-accept-text></span></label>
              </div>
              <div class="sp-repairs" data-place-repairs hidden></div>
              <details data-place-point-list><summary data-place-point-count></summary><div data-place-point-rows></div></details>
            </section>
            <div data-place-note></div>
          </div>
        </div>
      </div>
      <div class="sp-row sp-receipt" hidden><div data-place-receipt hidden role="status"></div>
        <button type="button" class="btn small" data-place-locate hidden>在主图查看</button>
      </div>
      <div class="sp-row sp-footer">
        <div data-place-status role="status"></div>
        <button type="button" class="btn primary" data-place-preview>预览生成</button>
        <button type="button" class="btn primary" data-place-confirm hidden>确认生成</button>
        <button type="button" class="btn" data-place-cancel hidden>取消</button>
      </div>
    </div>`);
  const root = document.getElementById('structure-placer');
  const get = id => root.querySelector('[data-place-'+id+']');
  const list = get('list'), search = get('search'), category = get('category');
  const canvas = get('map'), sample = get('sample'), stage = canvas.parentElement;
  const X = get('x'), Y = get('y'), variant = get('variant');
  const overwrite = get('overwrite'), tiles = get('tiles-only'), accept = get('accept');
  const preview = get('preview'), confirm = get('confirm'), cancel = get('cancel');
  const receipt = get('receipt'), show = get('locate');
  let layout = null, blocked = new Set(), selected = null, lastSite = null;
  let editState = false, phase = '', serial = 0, review = null, stale = false, needsMap = false;
  let conflicts = 0, protectedCells = 0, anchorConflict = null, outside = false;
  let layoutPending = Promise.resolve(), textureView = null;
  const detail = document.createElement('canvas');
  root.addEventListener('map-textures',()=>{ textureView = null; queue(); });
  const locked = () => stale || phase === 'apply' || phase === 'refresh';
  const alive = id => root.isConnected && id === serial;
  const hasObjects = () => !!layout && !!(layout.objects.length || layout.unresolved || layout.objects_ready === false);
  const point = () => inside(X.valueAsNumber,Y.valueAsNumber) ? {col:X.valueAsNumber,row:Y.valueAsNumber} : null;
  const index = (x,y) => y*width+x;
  const xy = p => '('+p.col+', '+p.row+')';
  function status(text,tone='') {
    get('status').textContent = text;
    get('status').dataset.tone = tone;
  }

  // 列表始终以原始文件名定位模板，分组和检索与工作台共用同一份目录。
  const directory = window.CTWStructureCatalog(catalog);
  const entries = new Map();
  for (const {row:item,group} of directory.entries) {
    const node = document.createElement('button');
    node.type = 'button';
    node.dataset.placeFile = item.file;
    const tag = ({repair:'可补点',mixed:'城堡守卫',blocks:'魔像与焦黑石',large:'大型'})[item.fixture_group] || '';
    node.title = (item.name || item.file)+' · '+group+' · '+item.file+(tag?' · '+tag:'')+
      (str(item.fixture_terms)?'\n附属记录 · '+item.fixture_terms:'');
    node.innerHTML = '<b>'+escape(item.name || item.file)+'</b><small>'+escape(item.file)+'</small>';
    if(tag) {
      const label = document.createElement('em');
      label.textContent=tag;
      node.firstChild.prepend(label);
    }
    node.setAttribute('aria-pressed','false');
    entries.set(item.file,{node});
  }
  if (!entries.has(filename)) filename = null;
  directory.populate(category);
  const scope = get('scope');
  const scopeChoices = [
    ['room','城堡与魔像房',r=>r.fixture_group==='mixed'||r.fixture_group==='blocks'],
    ['objects','含附属物记录',r=>str(r.fixture_terms)],
    ['new','本批附属物适配',r=>['reviewed','repair','mixed'].includes(r.fixture_group)],
    ['repair','可手动补点',r=>r.fixture_group==='repair'],
    ['mixed','联机城堡',r=>r.fixture_group==='mixed'],
    ['blocks','魔像房 · 焦黑石',r=>r.fixture_group==='blocks'],
    ['large','大型结构',r=>r.fixture_group==='large'],
  ];
  for(const [value,label,test] of scopeChoices) {
    const n=directory.entries.filter(e=>test(e.row)).length;
    if(n) scope.add(new Option(label+' · '+n,value));
  }
  scope.hidden=scope.options.length<2;
  let shownSearch = '', shownCategory = '', shownScope = '';
  function filter() {
    if (locked()) {
      search.value = shownSearch;
      category.value = shownCategory;
      scope.value = shownScope;
      return;
    }
    shownSearch = search.value;
    shownCategory = category.value;
    shownScope = scope.value;
    const test = scopeChoices.find(([key])=>key===shownScope)?.[2];
    const rows = directory.filter(shownSearch,shownCategory).filter(entry=>!test || test(entry.row));
    const frag = document.createDocumentFragment();
    for (const {row} of rows) frag.append(entries.get(row.file).node);
    get('count').textContent = rows.length+' / '+entries.size+' 项';
    list.replaceChildren(rows.length ? frag : '没有匹配的结构');
    list.scrollTop = 0;
    if (selected && !list.contains(selected)) {
      // 筛掉已选文件时，同时作废旧布局请求、预览和待确认的生成清单。
      serial++;
      phase = '';
      review = null;
      selected.setAttribute('aria-pressed','false');
      selected = filename = null;
      resetLayout();
      update();
    } else {
      selected?.scrollIntoView({block:'nearest'});
    }
  }
  search.oninput = category.onchange = scope.onchange = filter;
  list.onclick = e => {
    const node = e.target.closest('[data-place-file]');
    if (node && !locked() && !needsMap) load(node.dataset.placeFile,1);
  };
  variant.onchange = () => {
    if (!locked() && layout) load(filename,Number(variant.value));
  };

  const method=get('method'), emptySpot=get('empty');
  const fillStones=()=>!!layout && method.value==='room-stones';
  const native=()=>!!layout && (method.value==='room'||fillStones());
  const stones=()=>!!layout && method.value==='stones';
  const layerMode=()=>!native() && !stones();
  const needsConsent=()=>!layerMode() || layout?.requires_review===true;
  const actorName=id=>id==='dead_lord'?'亡灵领主':id==='zombie_solder'?'僵尸士兵':id==='primal_lava_golem'?'熔岩魔像':'焦黑石块';
  let occupancy=null;
  const activeCells=()=>stones() || fillStones()?layout.stoneCells:layout.cells;
  function initMethod() {
    method.replaceChildren(new Option('按层生成','layers'));
    occupancy=null;
    if (!layout) return;
    const opt=layout.room_modes;
    if (opt?.ready) method.add(new Option('游戏整座加载','room'));
    if(opt?.ready && opt?.stone_id!=null && opt.optional.length===2)method.add(new Option('整座＋补焦黑石','room-stones'));
    if(opt?.stone_id!=null) method.add(new Option('按层 · 焦黑石','stones'));
    if(opt?.ready && (opt.actors.some(o=>o.id!=='primal_lava_golem') || opt.optional.length)) method.value='room';
    else if(opt?.stone_id!=null) method.value='stones';
    method.title=opt?.reason || '切换方式后将重新核对落点';
  }
  function switchMethod() {
    if (locked() || !layout) return;
    selecting=null;fixes.clear();
    overwrite.checked=tiles.checked=accept.checked=false;
    attachmentInfo();update();thumbnail();
  }
  method.onchange=switchMethod;

  // A summed-area table makes checking a candidate O(1). The Rust side
  // checks the actual world again; this index never grants permission.
  function roomConflicts(x,y) {
    if(!layout || x<0 || y<0 || x+layout.width>width || y+layout.height>height) return Infinity;
    const pitch=width+1;
    if (!occupancy) {
      const closed=new Uint8Array(width*height);
      for(const i of blocked)closed[i]=1;
      for(const [left,top,w,h] of layout.room_modes.occupied||[]){
        for(let v=top;v<top+h;v++) closed.fill(1,index(left,v),index(left,v)+w);
      }
      occupancy=new Uint32Array(pitch*(height+1));
      for(let v=0;v<height;v++){
        let sum=0;
        for(let u=0;u<width;u++){
          const i=index(u,v), k=(v+1)*pitch+u+1;
          if (closed[i] || map.front[i]!==65535 || map.w2[i]!==65535 || (map.water?.[i]&31)!==0) sum++;
          occupancy[k]=occupancy[k-pitch]+sum;
        }
      }
    }
    const a=y*pitch+x,b=a+layout.width,c=a+pitch*layout.height;
    return occupancy[c+layout.width]-occupancy[b]-occupancy[c]+occupancy[a];
  }
  emptySpot.onclick=()=>{
    if(locked() || !native() || needsMap)return;
    const current=point(), last=current || {col:cx-layout.width/2,row:cy-layout.height/2};
    let best=null,dist=Infinity;
    for(let row=0;row+layout.height<=height;row++)for(let col=0;col+layout.width<=width;col++){
      if (roomConflicts(col,row)>0)continue;
      const d=(row-last.row)**2+(col-last.col)**2;
      if (d<dist) {best={col,row};dist=d;}
    }
    if (!best) {revoke();controls();status('当前图上找不到足够的双层空地，可切换到按层生成。','warn');return;}
    accept.checked=false;
    choose(best);
    cx=best.col+layout.width/2;cy=best.row+layout.height/2;cursor=null;resize();
  };
  function roomMarkers() {
    if (!layout || layerMode()) return [];
    const m=layout.room_modes;
    return stones()?m.stone_points:m.actors.concat(m.optional);
  }
  let selecting = null;
  const fixes = new Map();
  const selectedPoints = () => !layout || tiles.checked ? [] : [...fixes.values()].map(({record,col,row})=>[record,col,row]);
  const objectList = () => fixes.size ? sorted(layout.objects.concat([...fixes.values()])) : layout.objects;
  const remaining = () => layerMode() ? (layout?.unresolved || 0) - fixes.size : 0;
  function optionsFor(record) {
    const p = point();
    if (!layout || !p || tiles.checked) return [];
    return (layout.support_points || []).filter(([x,y])=>{
      const col=p.col+x, row=p.row+y;
      if (!inside(col,row) || !inside(col,row+1)) return false;
      const i=index(col,row), j=index(col,row+1);
      return map.front[i]===65535 && !blocked.has(i) && !blocked.has(j) &&
        ![...fixes.values()].some(m=>m.record!==record && m.col===x && m.row===y);
    });
  }
  function setFix(item, col, row) {
    fixes.set(item.record,{id:item.id,name:item.name,record:item.record,col,row});
  }
  function repairChange() {
    accept.checked=false;
    attachmentInfo();
    update();
    thumbnail();
  }
  function pickRepair(p) {
    const origin=point(), item=selecting;
    if (!origin || !item) return;
    const x=p.col-origin.col, y=p.row-origin.row;
    if (!optionsFor(item.record).some(([u,v])=>u===x && v===y)) {
      status('请选择结构内标为绿色的空格，或取消补点。','warn'); return;
    }
    setFix(item,x,y); selecting=null;
    repairChange();
  }
  function showRepairButtons() {
    const box = get('repairs');
    box.replaceChildren();
    box.hidden = !layout?.repairable?.length || !layout?.partial_ready;
    if (box.hidden) return;
    function button(text, prop, key, action, disabled=false) {
      const b = document.createElement('button');
      b.type='button'; b.className='btn small'; b.textContent=text;
      b.setAttribute('data-place-'+prop,key);
      b.disabled=disabled;
      b.onclick=()=>{if (!locked() && !tiles.checked) action();};
      box.append(b);
      return b;
    }
    for (const item of layout.repairable) {
      const done=fixes.get(item.record), active=selecting===item;
      const text = (active?'取消补点':item.name+' #'+item.record) + (done && !active ? ' '+xy(done) : '');
      const b=button(text,'fix',item.record,()=>{
        if (!active && !point()) { status('先点击地图确定结构位置，再补选附属点。','warn'); return; }
        selecting = active ? null : item;
        repairChange();
        if (selecting) {
          const focusScale=Math.min(18,stage.clientWidth/(layout.width+2),stage.clientHeight/(layout.height+2));
          if (view && fitUnit()>0 && view.s<focusScale) scale(focusScale/view.s);
          else revealAnchor();
          canvas.focus();
        }
      });
      b.setAttribute('aria-pressed',String(active));
      if (done) button('撤下','unfix',item.record,()=>{fixes.delete(item.record);selecting=null;repairChange();});
    }
    button('一键推荐','suggest','',()=>{
      if(!point()) { status('请先在地图上选择结构位置。','warn'); return; }
      selecting=null;
      for (const item of layout.repairable) {
        if (fixes.has(item.record)) continue;
        const cells=optionsFor(item.record);
        const best=cells.find(([x])=>x===item.column) || cells[0];
        if(best) setFix(item,...best);
      }
      repairChange();
      if (fixes.size < layout.repairable.length) status('剩余记录没有可用支撑格，请调整结构位置或跳过。','warn');
    }, fixes.size===layout.repairable.length);
    if (selecting) {
      const hint=document.createElement('strong');
      hint.textContent='点击绿色空格给 '+selecting.name+' 补点';
      box.append(hint);
    }
  }
  function controls() {
    const edit = canEdit() === true, busy = locked();
    editState = edit;
    list.inert = busy || needsMap;
    variant.disabled = busy || !layout || layout.variant_count < 2;
    get('refresh').disabled = busy;
    X.disabled = Y.disabled = get('clear').disabled = busy;
    method.disabled=busy || !layout || method.options.length<2;
    get('method-label').hidden=!layout || method.options.length<2;
    emptySpot.hidden=!native();emptySpot.disabled=busy || !native();
    tiles.hidden = tiles.parentElement.hidden = !hasObjects() || !layerMode();
    tiles.disabled = busy || !hasObjects() || !layerMode();
    accept.parentElement.hidden = !needsConsent() || tiles.checked;
    accept.disabled = busy || accept.parentElement.hidden || !!selecting;
    get('repairs').inert=busy;
    get('attachments').hidden = !layout || tiles.checked || (layerMode() && !(layout.objects.length || layout.skipped?.length));
    overwrite.parentElement.hidden=native();
    overwrite.disabled = busy || !layout || native();
    preview.hidden = !!review || phase === 'preview' || phase === 'apply';
    preview.textContent = edit ? '预览生成' : enableEdit ? '开启编辑并预览' : '仅可查看';
    preview.disabled = busy || !!phase || !!problem() || (!edit && !enableEdit);
    confirm.hidden = !review && phase !== 'apply';
    confirm.disabled = busy || !review || !edit;
    confirm.textContent = phase === 'apply' ? '正在生成…' : native() ? '确认整座加载' : review?.summary.overwritten ? '确认覆盖并生成' : '确认生成';
    confirm.classList.toggle('sp-risk',!!review?.summary.overwritten);
    cancel.hidden = !review && phase !== 'preview';
    show.hidden = !lastSite;
    show.disabled = busy || !!phase || !!review || needsMap;
    root.dataset.phase = phase || (review ? 'confirm' : 'browse');
  }
  function problem() {
    if (needsMap) return '请刷新地图后再操作。';
    if (!layout) return '请选择结构模板，可先在地图上选点。';
    if (!layout.ready || !str(layout.token)) return '此组合的图层尚不可生成。';
    if (native() && (!layout.room_modes?.ready || tiles.checked || overwrite.checked || fixes.size)) return '整座模式不可覆盖或手动改点，请重新选择。';
    if (stones() && (layout.room_modes?.stone_id==null || tiles.checked || fixes.size)) return '无法核对焦黑石落点。';
    if (native() && point() && !outside && (protectedCells || conflicts)) return '整座加载需要双层空地。点击「找空地」或切换到按层生成。';
    if (!layerMode() && !accept.checked) return native() ? '请核对整座加载的影响并勾选确认。' : '请核对两处焦黑石位置并勾选确认。';
    if (layerMode() && !tiles.checked && (!layout.objects_ready || layout.unresolved) && !layout.partial_ready) return '附属对象未就绪，可勾选“仅生成方块”。';
    if (selecting) return '请在标出的绿色空格中补点，或点击“取消补点”。';
    if (!tiles.checked && layout.requires_review && !accept.checked) return remaining() && layout.partial_ready ?
      '有记录将跳过，请查看附属物清单并确认，或仅生成方块。' : '请核对附属物影响并勾选确认，或仅生成方块。';
    if (!layout.cells.length && (tiles.checked || !layout.objects.length)) return '没有可生成的内容。';
    if (!point()) return '请点击地图或填写有效的 X、Y 坐标。';
    if (outside) return '实占位置超出地图，请调整左上角。';
    if (protectedCells) return '与已有独立对象或结构重叠，无法覆盖，请调整位置。';
    if (anchorConflict) return '附属点 '+xy(anchorConflict)+' 需要空前景，请调整落点或仅生成方块。';
    if (conflicts && !overwrite.checked) return '存在地形冲突，请换位置或勾选“允许覆盖地形”。';
    return '';
  }
  function invalidate(message='本局地图已变化，请关闭弹窗后重新打开。') {
    stale = true;
    serial++;
    phase = '';
    review = null;
    controls();
    status(message,'error');
  }
  function revoke() {
    if (phase === 'preview') { serial++; phase = ''; }
    review = null;
  }
  const different = (old,id) => id !== null && old !== 65535 && old !== id;
  function collision(i,c) {
    return blocked.has(i) || (c ? different(map.front[i],c[2]) || different(map.w2[i],c[3]) : map.front[i] !== 65535);
  }
  function update() {
    if (locked()) return;
    revoke();
    const p = point();
    conflicts = protectedCells = 0;
    anchorConflict = null;
    outside = !!(p && layout && (p.col + layout.width > width || p.row + layout.height > height));
    if (p && layout) {
      function check(dx,dy,c,obj) {
        const x = p.col+dx, y = p.row+dy;
        if (!inside(x,y)) { outside = true; return; }
        // The template cell itself checks the foreground and terrain override.
        // Do not count an approved rail + trolley pair as a second conflict.
        if (obj?.template_front != null) return;
        const i = index(x,y);
        if (blocked.has(i)) protectedCells++;
        else if (!c && map.front[i] !== 65535) anchorConflict ??= {col:x,row:y};
        else if (collision(i,c)) conflicts++;
      }
      for (const c of activeCells()) check(c[0],c[1],c);
      if (!tiles.checked) for (const o of objectList()) check(o.col,o.row,null,o);
    }
    if(native() && p && !outside) conflicts=roomConflicts(p.col,p.row);
    const notes = [];
    if (layerMode() && layout?.note) notes.push(layout.note);
    if (layerMode() && layout?.room_modes?.reason && layout?.ready) notes.push(layout.room_modes.reason);
    if (layout?.cells.length>4096) notes.push('大型模板，请核对两层的改动范围后再确认');
    if (layout?.unresolved && !tiles.checked && !layout.skipped?.length) notes.push(layout.unresolved+' 个对象未解析');
    if (layout) {
      get('total').textContent = layout.cells.length+' 格 · '+(tiles.checked ? '仅方块' :
        stones() ? '2 处焦黑石前景' : objectList().length+' 个附属点'+(fixes.size ? ' · 补点 '+fixes.size : '')+
        (native() && layout.room_modes.actors.length ? ' · '+layout.room_modes.actors.length+' 条出生记录':''));
      if (p) notes.unshift(protectedCells ? '已有结构或独立对象' : outside ? '超出边界' : anchorConflict ?
        '附属点有前景' : conflicts ? conflicts+' 格地形冲突' : '未见冲突');
    }
    notes.push(native() ? '整座模式仅在双层空地加载。橙色菱形为出生或待核对位置。' : '仅写入指定层，保留无关层。已有独立对象不可覆盖。');
    get('note').title = get('note').textContent = notes.join(' · ');
    controls();
    if (!phase && !needsMap) status(problem() || (canEdit() || enableEdit ? '已选 '+xy(p)+'，请先预览并核对生成清单。' : '当前仅可查看。'),
      (outside || protectedCells || anchorConflict || conflicts) ? 'warn' : '');
    queue();
  }
  function choose(p) {
    if (locked()) return;
    X.value = p?.col ?? '';
    Y.value = p?.row ?? '';
    update();
  }
  X.oninput = Y.oninput = X.onchange = Y.onchange = () => {
    update();
    revealAnchor();
  };
  overwrite.onchange = update;
  tiles.onchange = () => { accept.checked = false; selecting=null; attachmentInfo(); update(); thumbnail(); };
  accept.onchange = update;
  get('clear').onclick = () => { selecting=null; attachmentInfo(); choose(null); canvas.focus(); };

  // Both canvases have screen-sized backing stores. The camera stays in map units.
  let plane = null, zoom = 1, cx = width/2, cy = height/2, view = null;
  let cursor = null, drag = null, frame = 0, suppressed = false, loadingPalette = false;
  function terrain() {
    mapPalette?.update?.(map);
    plane = mapViewport.overview(map,'both',false);
    textureView = null;
    loadingPalette = mapPalette?.source?.() === 'loading';
    queue();
  }
  function context(node,w,h) {
    const d = Math.min(2,window.devicePixelRatio || 1);
    const a = Math.max(1,Math.round(w*d)), b = Math.max(1,Math.round(h*d));
    if (node.width !== a || node.height !== b) { node.width = a; node.height = b; }
    const ctx = node.getContext('2d');
    ctx.setTransform(a/w,0,0,b/h,0,0);
    ctx.clearRect(0,0,w,h);
    return ctx;
  }
  function dot(ctx,x,y,size,red) {
    ctx.beginPath();
    ctx.arc(x,y,clamp(size*.32,2.3,6),0,Math.PI*2);
    ctx.fillStyle = red ? colors[4] : '#fff';
    ctx.fill();
    ctx.strokeStyle = '#172331';
    ctx.lineWidth = 1.3;
    ctx.stroke();
  }
  function thumbnail() {
    const w = sample.clientWidth, h = sample.clientHeight;
    if (!w || !h) return;
    const ctx = context(sample,w,h);
    sample.nextElementSibling.hidden = !!layout;
    if (!layout) return;
    const s = Math.min(22,(w-12)/layout.width,(h-12)/layout.height);
    const x = (w-layout.width*s)/2, y = (h-layout.height*s)/2;
    for (const c of activeCells()) {
      ctx.fillStyle = colors[mask(c)];
      const side = Math.max(.8,s-(s>=6 ? .8 : 0));
      ctx.fillRect(x+c[0]*s,y+c[1]*s,side,side);
    }
    if (!tiles.checked) for (const o of objectList()) dot(ctx,x+(o.col+.5)*s,y+(o.row+.5)*s,s,false);
  }
  function fitUnit() { return Math.min(stage.clientWidth/width,stage.clientHeight/height); }
  function resize() {
    const unit = fitUnit();
    if (!unit) return;
    const max = Math.max(2,48/unit);
    zoom = clamp(zoom,1,max);
    const s = unit*zoom;
    const w = Math.min(stage.clientWidth,width*s), h = Math.min(stage.clientHeight,height*s);
    const dx = w/(2*s), dy = h/(2*s);
    cx = clamp(cx,dx,width-dx);
    cy = clamp(cy,dy,height-dy);
    view = {s,w,h,left:cx-dx,top:cy-dy};
    canvas.style.width = w+'px';
    canvas.style.height = h+'px';
    get('zoom').textContent = Math.round(zoom*100)+'%';
    get('zoom-out').disabled = zoom <= 1;
    get('zoom-in').disabled = zoom >= max;
    queue();
  }
  function position(e) {
    if (!view || !e) return null;
    const r = canvas.getBoundingClientRect();
    const u = (e.clientX-r.left)/r.width, v = (e.clientY-r.top)/r.height;
    if (!(u>=0 && u<1 && v>=0 && v<1)) return null;
    return {x:view.left+u*view.w/view.s,y:view.top+v*view.h/view.s};
  }
  function revealAnchor() {
    const p = point();
    if (!view || !p || zoom <= 1) return;
    const {left,top,w,h,s} = view;
    if (p.col >= left && p.col+1 <= left+w/s && p.row >= top && p.row+1 <= top+h/s) return;
    cx = p.col+.5;
    cy = p.row+.5;
    resize();
  }
  function hit(e) {
    const pos = position(e);
    if (!pos) return null;
    const col = Math.floor(pos.x), row = Math.floor(pos.y);
    return inside(col,row) ? {col,row} : null;
  }

  // Layout arrays are sorted once. Binary search skips offscreen rows and columns.
  const ax = a => Array.isArray(a) ? a[0] : a.col;
  const ay = a => Array.isArray(a) ? a[1] : a.row;
  const order = (a,b) => ay(a)-ay(b) || ax(a)-ax(b);
  function sorted(items) {
    return items.some((a,i)=>i && order(items[i-1],a)>0) ? items.slice().sort(order) : items;
  }
  function visible(items,p,paint) {
    if (!items.length) return;
    const {left,top,w,h,s} = view;
    const minX = Math.max(0,Math.floor(left)-p.col), minY = Math.max(0,Math.floor(top)-p.row);
    const maxX = Math.ceil(left+w/s)-p.col, maxY = Math.ceil(top+h/s)-p.row;
    if (minX >= maxX || minY >= maxY) return;
    function lower(y,x,start) {
      let end = items.length;
      while (start < end) {
        const mid = Math.floor((start+end)/2), a = items[mid];
        if (ay(a)<y || (ay(a)===y && ax(a)<x)) start = mid+1;
        else end = mid;
      }
      return start;
    }
    let i = lower(minY,minX,0);
    while (i < items.length) {
      const a = items[i], x = ax(a), y = ay(a);
      if (y >= maxY) break;
      if (x < minX || x >= maxX) { i = lower(y+(x >= maxX ? 1 : 0),minX,i+1); continue; }
      const col = p.col+x, row = p.row+y;
      if (inside(col,row)) paint(a,(col-left)*s,(row-top)*s,index(col,row));
      i++;
    }
  }
  function draw() {
    frame = 0;
    if (!view || !plane || !root.isConnected) return;
    const {s,w,h,left,top} = view, ctx = context(canvas,w,h);
    if (s>=7 && mapViewport.previewTerrain) {
      if (textureView !== view) {
        const backdrop = context(detail,w,h);
        mapViewport.previewTerrain(backdrop,map,view);
        textureView = view;
      }
      ctx.drawImage(detail,0,0,w,h);
    } else {
      const sky = ctx.createLinearGradient(0,-top*s,0,(height-top)*s);
      sky.addColorStop(0,'#24475c'); sky.addColorStop(.28,'#325362'); sky.addColorStop(1,'#11181f');
      ctx.fillStyle = sky; ctx.fillRect(0,0,w,h);
      ctx.imageSmoothingEnabled = s<1;
      ctx.drawImage(plane,-left*s,-top*s,width*s,height*s);
    }
    const hover = drag?.moved ? null : hit(cursor), fixed = point(), p = fixed || hover;
    let hint = fixed ? '点击改点 · 方向键微调' : '滚轮缩放 · 拖动平移 · 点击选点';
    if (hover) {
      const i = index(hover.col,hover.row);
      const label = id => id === 65535 ? '空' : mapPalette?.label?.(id) || '#'+id;
      const dx = fixed ? hover.col-fixed.col : -1, dy = fixed ? hover.row-fixed.row : -1;
      const cell = fixed && layout && activeCells().find(c=>c[0]===dx && c[1]===dy);
      const obj = fixed && !tiles.checked && layout && objectList().filter(o=>o.col===dx && o.row===dy).map(o=>o.name||o.id).join('、');
      const change = (old,id) => label(old)+(id!=null && id!==old ? ' → '+label(id) : '');
      const extra = fixed && roomMarkers().filter(o=>o.col===dx && o.row===dy).map(o=>actorName(o.id)).join('、');
      hint = xy(hover)+(obj ? ' · '+obj : '')+(extra ? ' · '+extra : '')+
        ' · 前景 '+change(map.front[i],cell?.[2])+' · 内层 '+change(map.w2[i],cell?.[3])+
        (blocked.has(i) ? ' · 已有独立对象或结构' : cell||obj ? '' : fixed ? ' · 点击改点' : ' · 点击选点');
    }
    if (selecting && fixed) {
      const valid=hover && optionsFor(selecting.record).some(([x,y])=>fixed.col+x===hover.col&&fixed.row+y===hover.row);
      hint=hover ? xy(hover)+(valid ? ' · 点击补放 '+selecting.name : ' · 请选绿色十字格') : '绿色十字格可补点 · 拖动平移';
    }
    if (get('hover').textContent !== hint) get('hover').title = get('hover').textContent = hint;
    if (!p) return;
    const x = (p.col-left)*s, y = (p.row-top)*s;
    if (layout) {
      ctx.globalAlpha = fixed ? .87 : .76;
      const gap = s>=8 ? 1 : 0;
      visible(activeCells(),p,(c,u,v,i)=>{
        ctx.fillStyle = colors[collision(i,c) ? 4 : mask(c)];
        ctx.fillRect(u+gap/2,v+gap/2,s-gap,s-gap);
        if (s>=8) {
          ctx.strokeStyle = '#121b29bb'; ctx.lineWidth = 1;
          ctx.strokeRect(u+.5,v+.5,s-1,s-1);
        }
      });
      ctx.globalAlpha = 1;
      if (!tiles.checked) visible(objectList(),p,(o,u,v,i)=>dot(ctx,u+s/2,v+s/2,s,
        o.template_front == null ? collision(i,null) : blocked.has(i) || different(map.front[i],o.template_front)));
      if (!layerMode()) {
        ctx.save();
        if(native()) {
          ctx.strokeStyle=roomConflicts(p.col,p.row)>0 ? colors[4] : '#e9c88b';
          ctx.lineWidth=1.4;ctx.setLineDash([5,3]);ctx.strokeRect(x,y,s*layout.width,s*layout.height);
          ctx.setLineDash([]);
        }
        for (const m of roomMarkers()) {
          const u=x+(m.col+.5)*s,v=y+(m.row+.5)*s,r=clamp(s*.36,3,9);
          ctx.beginPath();ctx.moveTo(u,v-r);ctx.lineTo(u+r,v);ctx.lineTo(u,v+r);ctx.lineTo(u-r,v);ctx.closePath();
          ctx.fillStyle='#ff9453';ctx.strokeStyle='#411f09';ctx.fill();ctx.stroke();
        }
        ctx.restore();
      }
      if (selecting && fixed) {
        ctx.save();
        ctx.strokeStyle='#9cffe3'; ctx.lineWidth=1;
        for (const [dx,dy] of optionsFor(selecting.record)) {
          const u=x+dx*s,v=y+dy*s;
          const over=hover?.col===p.col+dx && hover?.row===p.row+dy;
          ctx.fillStyle=over ? '#e8ffbb' : '#72e58a';
          ctx.fillRect(u,v,s,s);
          if(s>=6) {
            ctx.strokeStyle=over ? '#fff' : '#173b29'; ctx.lineWidth=1.4;
            ctx.strokeRect(u+1,v+1,s-2,s-2);
          }
          if(s>=10) {
            ctx.beginPath();
            ctx.moveTo(u+s*.25,v+s*.5);ctx.lineTo(u+s*.75,v+s*.5);
            ctx.moveTo(u+s*.5,v+s*.25);ctx.lineTo(u+s*.5,v+s*.75);
            ctx.strokeStyle='#10371c';ctx.lineWidth=Math.min(2.5,s*.12);ctx.stroke();
          }
        }
        ctx.restore();
      }
    }
    // The corner marks the anchor even when the first grid cell is empty.
    const arm = clamp(s*.8,6,16);
    ctx.beginPath(); ctx.moveTo(x-1,y+arm); ctx.lineTo(x-1,y-1); ctx.lineTo(x+arm,y-1);
    ctx.lineWidth = 4; ctx.strokeStyle = '#132332'; ctx.stroke();
    ctx.lineWidth = 2; ctx.strokeStyle = fixed ? '#fff' : '#9dffef'; ctx.stroke();
  }
  function queue() { if (!frame) frame = requestAnimationFrame(draw); }
  function scale(factor,e) {
    if (drag || !view) return;
    const next = clamp(zoom*factor,1,Math.max(2,48/fitUnit()));
    const pos = position(e), p = point();
    if (pos) {
      cx += (pos.x-cx)*(1-zoom/next);
      cy += (pos.y-cy)*(1-zoom/next);
    } else if (p && factor>1) {
      cx = p.col+(layout?.width || 1)/2;
      cy = p.row+(layout?.height || 1)/2;
    }
    zoom = next;
    cursor = e || null;
    resize();
  }
  get('zoom-in').onclick = () => scale(1.5);
  get('zoom-out').onclick = () => scale(1/1.5);
  get('fit').onclick = () => { zoom = 1; cx = width/2; cy = height/2; cursor = null; resize(); };
  canvas.onwheel = e => {
    e.preventDefault(); e.stopPropagation();
    if (e.deltaY) scale(e.deltaY<0 ? 1.25 : .8,e);
  };
  canvas.onpointerdown = e => {
    if (e.button || drag || !view) return;
    suppressed = false;
    drag = {id:e.pointerId,x:e.clientX,y:e.clientY,cx,cy,s:view.s,moved:false};
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove = e => {
    cursor = e;
    if (!drag) return queue();
    if (drag.id !== e.pointerId) return;
    const dx = e.clientX-drag.x, dy = e.clientY-drag.y;
    if (!drag.moved && Math.hypot(dx,dy)<4) return;
    drag.moved = true;
    canvas.classList.add('sp-pan');
    cx = drag.cx-dx/drag.s; cy = drag.cy-dy/drag.s;
    resize();
  };
  canvas.onpointerup = canvas.onpointercancel = canvas.onlostpointercapture = e => {
    if (drag?.id !== e.pointerId) return;
    if (e.type === 'pointerup') canvas.onpointermove(e);
    suppressed = drag.moved || e.type !== 'pointerup';
    drag = null;
    canvas.classList.remove('sp-pan');
    queue();
  };
  canvas.onpointerleave = () => { cursor = null; queue(); };
  canvas.onclick = e => {
    const p = hit(e);
    if (!suppressed && !drag && p && !locked()) { canvas.focus(); if (selecting) pickRepair(p); else choose(p); }
    suppressed = false;
  };
  (root.closest('.dialog') || root).addEventListener('keydown',e=>{
    const delta = {ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
    const p = point();
    if (selecting && e.key==='Escape' && !locked()) { e.preventDefault(); e.stopPropagation(); selecting=null; repairChange(); return; }
    if (selecting || !delta || !p || locked() || !root.isConnected || e.target.matches('input,select')) return;
    e.preventDefault(); e.stopPropagation();
    choose({col:clamp(p.col+delta[0],0,width-1),row:clamp(p.row+delta[1],0,height-1)});
    revealAnchor();
  });

  function checkedLayout(data,file,n) {
    const id = v => v === null || (count(v) && v < 65535);
    const validCell = c => Array.isArray(c) && count(c[0]) && c[0]<data.width &&
      count(c[1]) && c[1]<data.height && id(c[2]) && id(c[3]) && mask(c);
    if (!data || data.file !== file || data.variant !== n || !count(n) || !n ||
        !count(data.variant_count) || data.variant_count<n || (data.ready && !str(data.token)) ||
        !count(data.width) || !count(data.height) || !data.width || !data.height ||
        !Array.isArray(data.cells) || !data.cells.every(validCell) ||
        !Array.isArray(data.objects) || !data.objects.every(o=>count(o?.col) && count(o.row)) ||
        !Array.isArray(data.blocked) || !data.blocked.every(c=>Array.isArray(c) && inside(c[0],c[1])) ||
        typeof data.ready !== 'boolean' || typeof data.objects_ready !== 'boolean' || !count(data.unresolved)) {
      throw Error('结构布局不完整或与选择不一致');
    }
    if ((data.skipped != null && (!Array.isArray(data.skipped) || !data.skipped.every(str))) ||
        (data.attachment_notes != null && (!Array.isArray(data.attachment_notes) || !data.attachment_notes.every(str))) ||
        (data.merged != null && !count(data.merged)) ||
        (data.requires_review != null && typeof data.requires_review !== 'boolean') ||
        (data.partial_ready != null && typeof data.partial_ready !== 'boolean') ||
        (data.partial_ready && (data.objects_ready || !data.requires_review || !data.unresolved ||
          data.skipped?.length !== data.unresolved || !data.objects.length)) ||
        data.objects.some(o=>o.template_front!=null && (!id(o.template_front) ||
          !data.cells.some(c=>c[0]===o.col && c[1]===o.row && c[2]===o.template_front)))) {
      throw Error('附属物清单与模板图层不一致');
    }
    if (data.repairable != null) {
      const ids = new Set(), entries = new Set();
      if (!Array.isArray(data.repairable) || data.repairable.length>data.unresolved ||
          !Array.isArray(data.support_points) ||
          !data.repairable.every(r=>str(r?.name) && str(r.id) && count(r.record) && r.record>0 && count(r.index) &&
            r.index<data.unresolved && !ids.has(r.record) && !entries.has(r.index) && ids.add(r.record) && entries.add(r.index)) ||
          !data.support_points.every(a=>Array.isArray(a) && a.length===2 && count(a[0]) &&
            count(a[1]) && a[0]<data.width && a[1]+1<data.height &&
            data.cells.some(c=>c[0]===a[0] && c[1]===a[1]+1 && c[2]!=null) &&
            !data.cells.some(c=>c[0]===a[0] && c[1]===a[1] && c[2]!=null) &&
            !data.objects.some(o=>o.col===a[0] && o.row===a[1]))) throw Error('补点清单与支撑格不匹配');
    }
    const modes=data.room_modes;
    const marker=m=>str(m?.id) && count(m.col) && count(m.row) && m.col<data.width && m.row<data.height;
    let stoneCells;
    if(modes!=null){
      if(typeof modes.ready!=='boolean' || !['actors','optional','stone_points'].every(k=>
        Array.isArray(modes[k]) && modes[k].length<=128 && modes[k].every(marker)) ||
        !Array.isArray(modes.occupied) || !modes.occupied.every(a=>Array.isArray(a) && a.length===4 &&
          a.every(count) && a[2]>0 && a[3]>0 && a[0]+a[2]<=width && a[1]+a[3]<=height) ||
          (modes.ready && (data.variant_count!==1 || !str(modes.note))) ||
          modes.actors.some(o=>!['zombie_solder','dead_lord','primal_lava_golem'].includes(o.id)) ||
          modes.optional.some(o=>o.id!=='primal_stone_charred_03')) throw Error('整座模板清单与当前世界不一致');
      if(modes.stone_id!=null) {
        if(!id(modes.stone_id) || modes.stone_points.length!==2 || modes.stone_points.some(m=>m.id!=='primal_stone_charred_03')) throw Error('焦黑石材质未核实');
        let changed=0;
        stoneCells=sorted(data.cells.map(c=>{
          if (!modes.stone_points.some(o=>o.col===c[0] && o.row===c[1]) || c[2]==null) return c;
          changed++;return [c[0],c[1],modes.stone_id,c[3]];
        }));
        if(changed!==2) throw Error('焦黑石位置未核实');
      }
    }
    return {...data,cells:sorted(data.cells),stoneCells,objects:sorted(data.objects)};
  }
  function attachmentInfo() {
    const box = get('attachments'), listing = get('point-list');
    box.hidden = true;
    listing.open = false;
    get('attachment-summary').textContent = '';
    get('point-rows').replaceChildren();
    if (!layout) return;
    showRepairButtons();
    const objects=objectList();
    const notes = layerMode() ? [...(layout.attachment_notes || [])] : [];
    if(native()) notes.unshift(layout.room_modes.note);
    if(fillStones())notes.push('加载后若缺焦黑石，仅在核对无误的两处原坑口补前景，保留已有物件和内层。');
    if(stones()) notes.push('使用两块焦黑石替代坑口前景，内层不变。单独物件不会生成。');
    const skipped=(!layerMode()?[]:(layout.skipped || [])).filter((_,index)=>!layout.repairable?.some(o=>o.index===index && fixes.has(o.record)));
    if (layerMode() && !objects.length && !skipped.length) return;
    const lines = document.createDocumentFragment();
    const add = (label, skip=false) => {
      const line = document.createElement('div');
      line.textContent = label;
      line.className = skip ? 'sp-skipped' : '';
      lines.append(line);
    };
    for (const reason of skipped) add('跳过 · '+reason,true);
    for(const point of roomMarkers()) {
      const name=actorName(point.id);
      const kind=stones()?'替换前景':point.id==='primal_stone_charred_03'?(fillStones()?'按需补前景':'待核对物件'):'出生标记';
      add(xy(point)+' '+name+' · '+kind);
    }
    for (const item of objects) {
      const shared = item.template_front == null ? '' : ' · 保留前景 '+(mapPalette?.label?.(item.template_front) || '#'+item.template_front);
      add((item.record ? '自选 · ':'')+'('+item.col+', '+item.row+')  '+(item.name || item.id)+shared);
    }
    get('point-rows').append(lines);
    get('point-count').textContent = (stones()?'替换 2 处坑口':('附属物 '+objects.length+' 个'+
      (native() && layout.room_modes.actors.length ? ' · 出生标记 '+layout.room_modes.actors.length+' 条':'')+
      (native() && layout.room_modes.optional.length ? ' · 待核对 2 处':'')))+(skipped.length ? ' · 跳过 '+skipped.length+' 条' : '')+' · 相对坐标';
    get('attachment-summary').textContent = notes.join('，');
    get('accept-text').textContent = fillStones()?'确认整座加载并补前景':native() ? '确认整座加载影响' : stones() ? '确认替换两处坑口' : skipped.length ? '按清单生成可用附属物' : fixes.size ? '确认补点与附属物' : '确认附属物影响';
    box.classList.toggle('sp-attention',needsConsent());
    box.hidden = tiles.checked;
  }
  function resetLayout() {
    layout = null;
    initMethod();
    selecting=null;
    fixes.clear();
    blocked.clear();
    overwrite.checked = tiles.checked = accept.checked = false;
    attachmentInfo();
    get('title').textContent = filename || '本局地图';
    get('title').title = filename || '';
    get('size').textContent = get('total').textContent = get('note').textContent = '';
    variant.replaceChildren(new Option('—',''));
    thumbnail();
    queue();
  }
  async function load(file,n) {
    if (locked() || needsMap) return;
    if (!live()) return invalidate();
    revoke();
    const ticket = ++serial;
    phase = 'layout';
    filename = file;
    selected?.setAttribute('aria-pressed','false');
    selected = entries.get(file)?.node;
    selected?.setAttribute('aria-pressed','true');
    resetLayout();
    controls();
    status('正在读取结构布局…');
    try {
      // Only one server-side sample is retained. Coalesce rapid template
      // changes so a slower, older request cannot take over that sample.
      const pending = layoutPending.then(()=>alive(ticket) && live() ?
        invoke('get_structure_layout',{...owner,filename:file,variant:n}) : null);
      layoutPending = pending.catch(()=>null);
      const result = await pending;
      if (!alive(ticket)) return;
      if (!live() || wrongOwner(result)) return invalidate();
      if (result?.ok !== true) throw Error(result?.error || '未收到布局');
      layout = checkedLayout(result.layout,file,n);
      initMethod();
      attachmentInfo();
      for (const [x,y] of layout.blocked) blocked.add(index(x,y));
      const options = document.createDocumentFragment();
      for (let i=1;i<=layout.variant_count;i++) options.append(new Option(i+' / '+layout.variant_count,String(i)));
      variant.replaceChildren(options);
      variant.value = String(n);
      get('title').textContent = layout.name || file;
      get('title').title = (layout.name || file)+' · '+file;
      get('size').textContent = layout.width+' × '+layout.height;
      phase = '';
      update();
      thumbnail();
    } catch (e) {
      if (!alive(ticket)) return;
      phase = '';
      resetLayout();
      controls();
      status('读取失败，'+error(e)+'。可重新选择模板。','error');
    }
  }

  async function reload() {
    if (locked()) return;
    if (!needsMap && !live()) return invalidate();
    const file = filename, n = layout?.variant || 1;
    revoke();
    const ticket = ++serial;
    needsMap = true;
    phase = 'refresh';
    resetLayout();
    controls();
    status('正在刷新地图与结构布局…');
    try {
      const fresh = await refresh();
      if (!alive(ticket)) return;
      if (!fresh) throw Error('没有收到新地图');
      if (!validMap(fresh) || !current()) return invalidate();
      map = fresh;
      terrain();
      needsMap = false;
      phase = '';
      if (file) await load(file,n);
      else update();
    } catch (e) {
      if (!alive(ticket)) return;
      phase = '';
      controls();
      status('地图刷新失败，'+error(e)+'。请点击“刷新地图”核对。','error');
    }
  }
  get('refresh').onclick = () => reload();
  function request() {
    const p = point();
    if (!layout || !p) return null;
    const args = {filename,variant:Number(variant.value),...p,overwrite:overwrite.checked,tiles_only:tiles.checked,token:layout.token};
    if (!tiles.checked && needsConsent() && accept.checked) args.accept_review = true;
    if(native()) args.whole_room=true;
    if(stones() || fillStones()) args.charred_stones=true;
    if (!tiles.checked && fixes.size) args.repairs = selectedPoints();
    return args;
  }
  function unchanged(args) {
    const next = request();
    return !!next && JSON.stringify(args) === JSON.stringify(next);
  }
  function matches(s,a) {
    return s && s.file === a.filename && s.variant === a.variant && s.token === a.token &&
      s.col === a.col && s.row === a.row &&
      [s.cells,s.changed_cells,s.layers,s.objects,s.overwritten].every(count) &&
      s.cells === layout.cells.length && s.changed_cells <= s.cells &&
      s.layers >= s.changed_cells && s.layers <= 2*s.changed_cells &&
      s.objects === (a.tiles_only ? 0 : objectList().length) &&
      (s.whole_room ?? false) === (a.whole_room ?? false) &&
      (s.charred_stones ?? false) === (a.charred_stones ?? false) &&
      (!a.whole_room || (s.actors===layout.room_modes.actors.length && s.optional_objects===layout.room_modes.optional.length &&
        !s.overwritten && s.changed_cells===layout.cells.length)) &&
      JSON.stringify(s.repairs || []) === JSON.stringify(a.repairs || []) &&
      (s.tiles_only == null || s.tiles_only === a.tiles_only) &&
      (!a.accept_review || (s.accept_review === true && s.skipped === remaining() &&
        s.merged === (layout.merged || 0))) &&
      s.overwritten <= s.layers && (a.overwrite || !s.overwritten);
  }
  function dismiss(text,tone='') {
    revoke();
    controls();
    status(text,tone);
  }
  cancel.onclick = () => {
    if (review || phase === 'preview') dismiss('已取消，未提交生成。');
  };
  preview.onclick = async e => {
    if (phase || stale || review || !root.isConnected || e.detail > 1) return;
    if (!live()) return invalidate();
    if (problem()) return status(problem(),'warn');
    const args = request();
    if (args.variant !== layout.variant || (args.tiles_only && !hasObjects())) return;
    const ticket = ++serial;
    phase = 'preview';
    controls();
    try {
      if (!canEdit()) {
        if (!enableEdit) throw Error('当前仅可查看');
        status('正在开启地图编辑…');
        const enabled = await enableEdit();
        if (!alive(ticket)) return;
        if (!live()) return invalidate();
        if (enabled !== true || !canEdit()) throw Error('未能开启地图编辑');
        if (!unchanged(args)) throw Error('放置条件已改变');
      }
      status('正在核对实占格和覆盖范围…');
      const expires = Date.now()+120000;
      const r = await invoke('preview_structure_generation',{...owner,...args});
      if (!alive(ticket)) return;
      if (!live() || wrongOwner(r)) return invalidate();
      if (r?.ok !== true) throw Error(r?.error || '未收到预览');
      const s = r.summary;
      if (!canEdit() || !unchanged(args) || !str(r.confirmation) || !matches(s,args)) {
        throw Error('预览与当前布局或编辑状态不一致，请刷新后重试');
      }
      if (Date.now()>=expires) throw Error('预览已过期');
      review = {args,summary:{...s},confirmation:r.confirmation,expires};
      phase = '';
      controls();
      status((s.overwritten ? '将覆盖 '+s.overwritten+' 层，请谨慎确认！' : '覆盖 0 层')+
        ' · '+(layout.name || filename)+' · 组合 '+s.variant+' '+xy(s)+' · 实占 '+s.cells+
        ' 格，改动 '+s.changed_cells+' 格 / '+s.layers+' 层，生成 '+s.objects+' 个对象'+
        (args.tiles_only ? '（仅方块）' : s.skipped ? '，跳过 '+s.skipped+' 条' : '')+
        (args.whole_room ? ' · 整座加载'+(s.actors?' · 含 '+s.actors+' 条出生标记':'')+
          (args.charred_stones?' · 缺少焦黑石时补前景（最多 2 处）':s.optional_objects?' · 另核对 '+s.optional_objects+' 处焦黑石':'') : args.charred_stones?' · 两处焦黑石前景':'')+
        (s.repairs?.length ? '，含 '+s.repairs.length+' 个补点' : '')+
        (s.merged ? '，合并 '+s.merged+' 条重复记录' : '')+' · 120 秒内确认',s.overwritten || args.accept_review ? 'warn' : '');
    } catch (e) {
      if (alive(ticket)) dismiss('无法预览，'+error(e)+'。未提交生成。','error');
    }
  };

  function report(text,tone) {
    if (!root.isConnected) { toast(text); return; }
    receipt.hidden = receipt.parentElement.hidden = false;
    receipt.dataset.tone = tone;
    receipt.textContent = text;
    receipt.scrollTop = 0;
  }
  confirm.onclick = async e => {
    if (!review || phase || stale || !root.isConnected || e.detail>1) return;
    if (!live()) return invalidate();
    const {args,summary:s,confirmation,expires} = review;
    if (Date.now()>=expires) return dismiss('预览已过期，请重新预览。','warn');
    if (!canEdit() || !unchanged(args) || problem() || !matches(s,args)) {
      return dismiss('放置条件或编辑状态已改变，请重新预览。','warn');
    }
    // Consume before dispatch. No callback may reuse a confirmation, even on transport failure.
    const site = {col:s.col,row:s.row,width:layout.width,height:layout.height,cells:activeCells(),
      objects:args.tiles_only ? [] : objectList(),name:layout.name || filename};
    review = lastSite = null;
    receipt.hidden = receipt.parentElement.hidden = true;
    phase = 'apply';
    controls();
    status('正在生成并核验，请稍候…');
    let r;
    try {
      r = await invoke('apply_structure_generation',{...owner,confirmation,token:args.token});
    } catch (e) {
      r = {ok:false,error:error(e)};
    }
    const values = [r?.placed_cells,r?.placed_layers,r?.placed_objects];
    const warning = str(r?.history_warning) ? '生成记录警告 · '+r.history_warning.trim() : '';
    if (!live() || wrongOwner(r)) {
      report('会话已变化，生成结果未知，请核对原存档。'+warning,'error');
      if (root.isConnected) invalidate();
      return;
    }
    const actors=r?.actor_result;
    const consumed=Number(r?.consumed_layers??0), consumedCells=Number(r?.consumed_cells??0);
    const tilesFound=r?.optional_tiles??0, optional=r?.optional_confirmed??r?.optional_objects;
    const roomResult=!args.whole_room ? consumed===0 && consumedCells===0 :
      (r?.whole_room===true && actors?.expected===s.actors && count(actors.confirmed) &&
       count(actors.candidates) && actors.confirmed<=actors.candidates && actors.candidates<=s.actors &&
       count(consumed) && count(consumedCells) && consumedCells<=consumed && consumed<=actors.confirmed &&
       consumed<=layout.room_modes.actors.filter(m=>m.id==='primal_lava_golem').length &&
       count(r.optional_objects) && count(tilesFound) && count(optional) &&
       Math.max(tilesFound,r.optional_objects)<=optional && optional<=tilesFound+r.optional_objects &&
       optional<=s.optional_objects && r.requested_optional===s.optional_objects);
    const roomNotes=[];
    if(r?.cleanup_warning)roomNotes.push(r.cleanup_warning);
    if(args.whole_room && roomResult && s.actors){
      const kind=layout.room_modes.actors.some(m=>m.id==='primal_lava_golem')?'熔岩魔像':'城堡敌人';
      roomNotes.push(actors.readable===false ? kind+'名单读取失败，出生情况未知' :
        kind+' · 出生标记 '+s.actors+' 条，确认 '+actors.confirmed+' 只'+
          (actors.candidates>actors.confirmed?'，另有 '+(actors.candidates-actors.confirmed)+' 只同类待辨认':'')+
          (s.actors>actors.candidates?'，未核对到 '+(s.actors-actors.candidates)+' 条':'')+
          (actors.read_errors?'，部分名单未读到':''));
      if(consumed)roomNotes.push('游戏已使用 '+consumed+' 个出生方块');
    }
    if(args.whole_room && roomResult && s.optional_objects){
      roomNotes.push('焦黑石 '+optional+' / '+s.optional_objects+' 处（物件 '+r.optional_objects+'，方块 '+tilesFound+'）');
    }
    const pendingRoom=args.whole_room && (!roomResult || !r?.complete || actors.readable===false || actors.confirmed<s.actors || optional<s.optional_objects);
    if(r?.stone_warning)roomNotes.push(r.stone_warning);
    if(fillStones() && r?.supplemented)roomNotes.push('已补放 '+r.supplemented+' 格焦黑石前景');
    const stoneResult=!args.charred_stones || (r?.charred_stones===true &&
      (args.whole_room ? (r.stone_warning || (count(r.supplemented) && r.supplemented<=tilesFound)) : r.stones_verified===2));
    const ok = stoneResult && roomResult && r?.ok === true && r.submitted === true && r.verified === true &&
      count(r.placed_cells) && count(r.placed_layers) && r.placed_cells+consumedCells === s.changed_cells &&
      r.placed_layers+consumed === s.layers && r.placed_objects === s.objects;
    const submitted = r?.submitted !== false || r?.ok === true || values.some(v=>v>0);
    const label = ok && args.whole_room ? (pendingRoom ? '房间主体已加载，部分内容待核对' : '整座加载已核对') :
      ok && args.charred_stones ? '已按层生成，两处焦黑石已核对' : ok ? (s.skipped ? '已按预览生成，跳过 '+s.skipped+' 条记录' : '生成成功') : r?.reverted === true ? '生成中止，方块已还原' : !submitted ? '生成失败' :
      args.whole_room && (r?.unknown || !values.some(v=>v>0)) ? '整座加载未确认，请核对地图，勿重复提交' :
      r?.ok === false && r.submitted === true ? '部分完成，需核对' : '生成结果未核验';
    const actual = values.map((v,i)=>count(v) ? v+' '+['格','层','个对象'][i] : '').filter(Boolean);
    // 写入核验与记录保存是两件事，旧回执的序号也不代表已经保存。
    const id = count(r?.record_index) ? ' #'+r.record_index : '';
    const saved = r?.persisted === true && !warning;
    const temporary = r?.persisted === false && (ok || !!id);
    const state = saved ? '已保存' : temporary ? '仅本次会话有效' : '';
    const record = state || id ? '生成记录'+state+id+' · 在「结构定位与删除」查看' : '';
    if (ok) {
      if(args.whole_room && (consumed || tilesFound || fillStones())){
        const hit=(points,c)=>Array.isArray(points) && points.some(p=>Array.isArray(p) && p[0]===s.col+c[0]&&p[1]===s.row+c[1]);
        site.cells=layout.cells.map(c=>hit(r.used_points,c)?[c[0],c[1],null,c[3]]:
          hit(r.stone_points,c)?[c[0],c[1],layout.room_modes.stone_id,c[3]]:c)
          .filter(c=>c[2]!=null || c[3]!=null);
      }
      const source = (s.skipped || pendingRoom ? '部分生成' : '生成') + (saved ? ' · 已保存' : temporary ? ' · 仅本次' : '');
      lastSite = {...site,name:source+' · '+site.name};
    }
    report([label,...roomNotes,warning,site.name+' '+xy(site),actual.length ? '实际写入 '+actual.join(' · ') : '',
      ok ? '' : r?.error || '回执不完整或与预览不一致',
      record].filter(Boolean).join('　'),!ok ? 'error' : warning || r?.cleanup_warning || r?.stone_warning || pendingRoom || s.skipped ? 'warn' : 'ok');
    phase = '';
    if (!root.isConnected) {
      if (submitted) {
        try { if (!await refresh()) toast('主图未刷新，请手动核对。'); }
        catch { toast('主图未刷新，请手动核对。'); }
      }
      return;
    }
    if (submitted) await reload();
    else dismiss('本次未提交，请核对回执后重新预览。','error');
  };
  show.onclick = () => {
    if (!lastSite || locked() || phase || review || needsMap) return;
    if (!live()) return invalidate();
    (root.closest('.dialog-overlay') || root.closest('.dialog') || root).remove();
    locate(lastSite);
  };

  const observer = new ResizeObserver(()=>{ resize(); thumbnail(); });
  observer.observe(stage);
  observer.observe(sample.parentElement);
  const timer = setInterval(()=>{
    if (!root.isConnected) {
      clearInterval(timer);
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
      return;
    }
    if (locked() || needsMap) return;
    if (!live()) return invalidate();
    if (loadingPalette && mapPalette.source() !== 'loading') {
      loadingPalette = false;
      textureView = null;
      plane = mapViewport.overview(map,'both',false);
      queue();
    }
    if (review && Date.now() >= review.expires) dismiss('预览已过期，请重新预览。','warn');
    else if (review && (!canEdit() || !unchanged(review.args))) dismiss('编辑状态或放置条件已改变，请重新预览。','warn');
    else if (!phase && !review && canEdit() !== editState) controls();
  },250);

  filter();
  if (!pid || !signature || !world_session || !live()) return invalidate();
  terrain();
  resize();
  choose(initialCell && inside(initialCell.col,initialCell.row) ? initialCell : null);
  if (filename) {
    entries.get(filename)?.node.scrollIntoView?.({block:'nearest'});
    await load(filename,1);
  }
};
