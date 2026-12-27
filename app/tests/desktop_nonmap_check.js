// Real desktop IPC and page state, with an isolated application profile.
// Only non-mutating reads. Keep user paths, world IDs and inventory out of the report.
(() => {
  if (window !== window.top) return;
  const result={ok:false,calls:{},issues:{},pages:{}};
  const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
  async function run(){
    for(let n=0;n<150 && !(window.CTWLive && window.navigate);n++)await delay(100);
    const invoke=window.__TAURI__.core.invoke;
    const status=await invoke('connection_status');
    if(!status.connected||!status.writable)throw Error('Requires an open supported single-player world');
    result.pid=status.pid;result.build=status.build;
    let owner=null;
    const inspect = async (cmd,args={})=>{
      const start=performance.now();
      try {
        const r=await invoke(cmd,args);
        const label=cmd.replace(/^(get_|read_)/,'');
        let n=r?.count;
        for(const key of ['dwarves','items','pets','nodes','creatures','quests','rows','spells','features','portals','recipes','skills','slots','events','fields']){
          if(Array.isArray(r?.[key])){n=r[key].length;break;}
        }
        if(cmd==='read_basics')owner=r?.world_session;
        if(cmd==='get_procurement_catalog' && r?.includes_unpriced===true && Array.isArray(r.rows)){
          result.priced=r.rows.filter(row=>row.price>0 && row.pack>0).length;
          result.products=r.total;
        }
        if(!r||r.ok===false||r.pid&&r.pid!==status.pid||r.world_session&&owner&&r.world_session!==owner){
          result.issues[label]=String(r?.error||r?.state||'invalid or changed session').slice(0,96);
        }
        result.calls[label]=[r?.ok??null,n??null,Math.round(performance.now()-start)];
        if(cmd==='get_xp_control_state')result.xp=[r.level,r.xp,r.next_xp,r.max_level,r.target_supported,r.native_pending];
        if(cmd==='read_time')result.clock=[r.ok,!!r.world_session,r.speed];
        if(cmd==='get_other_features')result.effects=r.features?.map(x=>[x.key,x.status]);
        if(cmd==='get_ctw_enhancement_state')result.rates=r.features?.map(x=>[x.key,x.available?x.enabled:String(x.error||x.state).slice(0,70)]);
        if(cmd==='get_magic_items')result.spells=r.items?.map(x=>[x.id,(x.params||x.fields||[]).filter(p=>p.located).length]);
        if(cmd==='get_skills')result.library=[r.pid===status.pid,r.world_session===owner,r.expected?.levels?.length];
        if(cmd==='get_stable_baseline_status')result.baseline=[r.ok,r.layout,r.connected_pid===status.pid];
        if(cmd==='get_pandora_status')result.pandora=[r.state,r.can_set_next,r.box_exists,r.remaining];
        if(cmd==='get_monster_portal_event_state')result.red=[r.state,r.verified,!!r.world_session];
      } catch(e){result.issues[cmd]=String(e).slice(0,135);}
    };
    for(const cmd of [
      'read_basics','read_time','get_timer_locks','get_xp_control_state','read_gold','read_dwarves','get_creature_list',
      'get_pet_houses','get_skills','read_items','get_category_catalog','get_resource_tech_control_state',
      'get_item_quick_settings','get_recipe_editor_catalog','get_tech_tree','get_tech_definitions','get_procurement_catalog',
      'get_magic_items','get_portals','get_magic_portal_duration_multiplier','get_other_features','get_ctw_enhancement_state',
      'get_monster_portal_event_state','get_wave_countdown_state','get_portal_director_presets','get_wave_catalog',
      'get_pandora_status','get_pandora_events','get_pandora_override_status','get_live_quest_log','get_live_world_fields',
      'get_save_manager_catalog','get_operation_history_state','get_operation_history',
      'get_connection_preflight_report','get_stable_baseline_status','run_stable_baseline_regression',
      'get_write_safety_status','read_embedded_data'
    ])await inspect(cmd,cmd==='get_procurement_catalog'?{include_all:true}:{});
    const recipe=await invoke('get_live_recipe_grid',{recipe_name:'ladder'});
    const nativeGrowth=recipe.can_grow===true && recipe.slot_storage===false && recipe.growth_mode==='native';
    const limitedGrowth=recipe.can_grow===false && typeof recipe.growth_error==='string' && !!recipe.growth_error.trim();
    result.recipe=[recipe.ok,recipe.id,recipe.grid?.length,recipe.revision?.length,recipe.capacity,
      recipe.world_session===owner,recipe.can_grow,recipe.slot_storage,recipe.growth_mode,recipe.output_count];
    if(!recipe.ok||recipe.grid?.length!==9||!recipe.revision||recipe.pid!==status.pid||recipe.world_session!==owner||
       !Number.isInteger(recipe.capacity)||recipe.capacity<0||recipe.capacity>9||
       !Number.isInteger(recipe.output_count)||recipe.output_count<1||
       (!nativeGrowth && (Number(result.build)===27594712 || !limitedGrowth)))
      result.issues.recipe=String(recipe.error||recipe.growth_error||'invalid recipe grid, identity or growth capability').slice(0,108);
    const routes={
      basics:['','rules'],creatures:['','training','pets'],items:['','quick','hidden','recipes','tech','shop'],
      magic:['','portals'],world:['','rates','director','pandora'],saves:['','inventory'],
      tools:['diagnostics','history','data','updates'],features:[''],overview:['']
    };
    for(const [page,sub] of Object.entries(routes).flatMap(([page,views])=>views.map(view=>[page,view]))){
      const started=performance.now();
      window.navigate(page,sub);
      await window.CTWLive.refresh();
      await delay(page==='tools'&&sub==='diagnostics'?900:260);
      const title=document.querySelector('h1')?.innerText;
      const bar=document.querySelector('#shell-error')?.innerText;
      const q=s=>document.querySelectorAll(s).length;
      const key=page+(sub?'/'+sub:'');
      result.pages[key]=[title,q('.switch:enabled'),q('.switch:disabled'),q('button:enabled'),Math.round(performance.now()-started)];
      if(!title||!q('button:enabled'))result.issues[key]='page did not render';
      if((page==='creatures'&&sub==='pets')||(page==='world'&&sub==='pandora')){
        const button=document.querySelector('[data-play-record]');
        for(let i=0;i<35&&button?.hidden;i++)await delay(55);
        (result.records??={})[sub]=button?.textContent;
        const disk=await invoke('get_recent_play_record',{topic:sub});
        if(disk.ok){
          const check=await invoke('get_recent_play_record',{topic:sub,known:disk.tag});
          const actual=sub==='pets'?await invoke('get_pet_houses'):await invoke('get_pandora_status');
          if(sub==='pets'){
            const matches=actual.pets.filter(p=>disk.data.pets.some(([serial,type])=>serial===p.serial&&p.pet_type===type));
            result.petSave=[actual.pets.length,disk.data.pets.length,matches.length,actual.auto_replenish?.enabled];
          }else{
            result.pandoraSave=[actual.chests.length,disk.data.chests.length,
              actual.chests.filter(c=>disk.data.chests.some(([n,x,y])=>c.serial===n&&c.col===x&&c.row===y)).length,disk.data.events.length];
          }
          if(!button || button.hidden || !check.unchanged || !disk.tag)result.issues[sub]='recent save unavailable';
        }else result.issues[sub]=String(disk.error||'read error').slice(0,95);
      }
      if(page==='creatures'&&!sub){
        const wait=async selector=>{
          for(let n=0;n<60&&!document.querySelector(selector);n++)await delay(75);
          return document.querySelector(selector);
        };
        const close=()=>document.querySelector('.dialog-head [data-action="close-dialog"]')?.click();
        const row=await wait('#dwarf-body tr[data-dwarf]');
        row?.click();
        const target=(await invoke('read_dwarves')).dwarves?.find(w=>w.index===Number(row?.dataset.dwarf));
        if(!target)result.issues.dwarf='missing selected resident';
        else{
          (await wait('[data-equip-edit]'))?.click();
          const pick=await wait('#equip-helmet');
          const slots=await invoke('read_dwarf_equipment',{address:target.address});
          const same=slots.slots?.filter(s=>Number(document.getElementById('equip-'+s.key)?.value)===s.value)?.length;
          result.equipment=[!!pick,slots.slots?.length,same,pick?.options.length];
          if(!pick || same!==8 || pick.options.length<2)result.issues.equipment='current slots or choices missing';
          close();
          (await wait('[data-backpack-cap]'))?.click();
          const input=await wait('#backpack-cap-input');
          const pack=await invoke('get_dwarf_backpack',{idx:target.index});
          result.backpack=[!!input,input?.valueAsNumber===pack.capacity,pack.ok];
          if(!input || !pack.ok || input.valueAsNumber!==pack.capacity)result.issues.backpack='unmatched capacity';
          close();
          // 只检查详情、生成选项和弹窗草稿，不提交任何写入。
          const info=await invoke('read_dwarf_skills',{address:target.address});
          const options=await invoke('get_dwarf_spawn_options');
          const native=(data,limit)=>data.growth_mode==='native' && limit===3 && data.growth_note==='';
          const limited=(data,limit)=>data.growth_mode!=='native' && Number.isInteger(limit) && limit>=0 && limit<=3 &&
            typeof data.growth_note==='string' && !!data.growth_note.trim() && !/安装/.test(data.growth_note);
          const sameWorld=data=>data.ok && data.pid===status.pid && data.world_session===owner;
          const fillThree=host=>{
            const fields=Array.from(document.querySelectorAll(host+' [data-skill-slot]'));
            if(fields.length!==3)return false;
            for(const field of fields){
              if(field.value)continue;
              const choice=Array.from(field.options).find(o=>o.value && !o.disabled);
              if(!choice || field.disabled)return false;
              field.value=choice.value;
              field.dispatchEvent(new Event('change',{bubbles:true}));
            }
            const input=document.querySelector(host+' [data-slot-value="2"]');
            if(!input || input.disabled)return false;
            input.value=input.valueAsNumber===0?'12.5':'0';
            input.dispatchEvent(new Event('input',{bubbles:true}));
            return new Set(fields.map(f=>f.value)).size===3;
          };
          if(info.slot_edit===true){
            (await wait('[data-personal-slots]'))?.click();
            const first=await wait('[data-slot-editor] [data-skill-slot="0"]');
            const choices=q('[data-slot-editor] [data-skill-slot]');
            const matches=Array.isArray(info.skills) && info.skills.every((s,i)=>
              document.querySelector('[data-slot-editor] [data-skill-slot="'+i+'"]')?.value===s.id &&
              Math.fround(document.querySelector('[data-slot-editor] [data-slot-value="'+i+'"]')?.valueAsNumber)===Math.fround(s.value));
            const supported=native(info,info.slot_limit);
            const bounded=limited(info,info.slot_limit) && info.slot_limit===Math.min(3,info.slot_capacity);
            const filled=fillThree('[data-slot-editor]');
            const enabled=q('[data-submit-slots]:enabled')===1;
            const feedback=document.querySelector('[data-slot-feedback]')?.textContent||'';
            result.slotPicker=[choices,first?.options.length,info.slot_limit,info.skills?.length,
              info.slot_capacity,info.growth_mode,supported,enabled];
            if(!sameWorld(info)||choices!==3||first?.options.length!==15||!info.slot_revision||!matches||
                !Number.isInteger(info.slot_capacity)||info.slot_capacity<info.skills.length||
                !(supported||bounded)||!filled||enabled!==(info.slot_limit===3)||
                (!enabled&&!feedback.includes(info.growth_note))||/安装/.test(feedback))
              result.issues.personalSlots='invalid skill limits, values or draft controls';
            close();
          }else if(!info.ok || !info.slot_error || options.spawn_skills_enabled===true){
            result.issues.personalSlots='missing skill editing capability';
          }
          if(options.spawn_skills_enabled===true){
            (await wait('[data-action="spawn-dwarf"]'))?.click();
            const spawn=await wait('[data-dwarf-spawn-skill] [data-skill-slot="0"]');
            const amount=q('[data-dwarf-spawn-skill] [data-skill-slot]');
            const random=Array.from(document.querySelectorAll('[data-dwarf-spawn-skill] select')).every(s=>!s.value) &&
              q('[data-live-dwarf-spawn-confirm]:enabled')===1;
            const limit=options.spawn_skill_limit;
            const supported=native(options,limit);
            const filled=fillThree('[data-dwarf-spawn-skill]');
            const enabled=q('[data-live-dwarf-spawn-confirm]:enabled')===1;
            const feedback=document.querySelector('[data-dwarf-spawn-result]')?.textContent||'';
            result.spawnPicker=[amount,spawn?.options.length,random,limit,options.growth_mode,supported,enabled];
            if(!sameWorld(options)||amount!==3||spawn?.options.length!==15||!random||!filled||
                !(supported||limited(options,limit))||enabled!==(limit===3)||
                (!enabled&&!feedback.includes(options.growth_note))||/安装/.test(feedback))
              result.issues.spawnSlots='invalid random or selected skill controls';
            close();
          }else if(!options.ok || info.slot_edit===true){
            result.issues.spawnSlots='missing spawn skill capability';
          }
          const skill=document.querySelector('[data-edit-skill]');
          if(skill){
            skill.click();
            result.personalSkill=!!(await wait('#skill-target'));
            if(!result.personalSkill)result.issues.skills='personal skill editor';
            close();
          }
        }
      }
      if(page==='features'){
        for(let n=0;n<40&&!q('[data-port-status]')&&document.querySelector('#hub-retry')?.hidden;n++)await delay(50);
        result.hub=document.querySelector('#hub-runtime')?.innerText;
        result.catalog=q('[data-port-status]');
        if(result.catalog!==71)result.issues.catalog=document.querySelector('#feature-method-summary')?.innerText||'missing feature rows';
      }
      if(page==='overview'){
        result.overview=document.querySelector('#ov-read')?.innerText;
        if(!result.overview||/加载中|读取中/.test(result.overview))result.issues.overview='overview still loading';
      }
      if(page==='basics'&&!sub)result.basicLevel=!document.querySelector('[data-action="apply-level"]')?.disabled;
      if(page==='world'&&!sub)result.switches=Array.from(document.querySelectorAll('[data-patch-key]:enabled'),b=>b.dataset.patchKey);
      if(page==='items'&&sub==='recipes'){
        const search=document.querySelector('#recipe-filter');
        search.value='ladder';
        search.dispatchEvent(new Event('input',{bubbles:true}));
        const pick=document.querySelector('[data-recipe-name="ladder" i]');
        pick?.click();
        for(let i=0;i<45&&!document.querySelector('[data-v2="save-runtime-recipe"]:enabled');i++)await delay(60);
        const apply=document.querySelector('[data-v2="save-runtime-recipe"]');
        const local=document.querySelector('[data-v2="sync-recipe-file"]');
        const output=document.querySelector('#recipe-output-count');
        const notice=document.querySelector('#recipe-notice')?.textContent||'';
        result.gridPanel=[!!pick,document.querySelector('.recipe-main-head .tag')?.innerText,
          q('[data-craft-cell].filled'),q('[data-craft-cell]'),q('[data-v2="save-runtime-recipe"]:enabled'),
          output?.valueAsNumber,Number(/安装/.test(notice))];
        if(!pick || result.gridPanel[3]!==9 || result.gridPanel[4]!==1 || result.gridPanel[6] ||
            !output || output.disabled || output.valueAsNumber!==recipe.output_count ||
            apply?.textContent.trim()!=='仅应用本局' || !local?.textContent.includes('保存完整配方到本地'))
          result.issues.recipePanel=notice||'missing recipe controls or unexpected installation prompt';
      }
      if(page==='world'&&!sub){
        const switches='.live-world [data-limit-key] .switch:enabled';
        for(let i=0;i<70&&q(switches)<2;i++)await delay(60);
        result.spellLimits=[q('.live-world .switch'),q(switches),q('[data-view-limits]')];
        if(result.spellLimits[0]!==11||result.spellLimits[1]!==2||result.spellLimits[2])
          result.issues.spellLimits=document.querySelector('#world-read-status')?.textContent||'missing controls';
      }
      if(page==='world'&&sub==='rates'){
        if(q('.rate-row .switch:enabled')!==11||q('[data-limit-key],.spell-limits'))
          result.issues.rateControls='倍率页开关数量或位置异常';
      }
      if(page==='items'&&sub==='shop'){
        const query=document.querySelector('#shop-filter');
        if(!query||q('[data-shop-product]')!==50||q('#shop-entry-name')||!q('[data-live-shop-entry-save]:enabled')){
          result.issues[key]='missing paged editor';
        }else{
          result.options=Number(document.querySelector('#shop-count').dataset.priced);
          query.value='wood';
          query.dispatchEvent(new Event('input',{bubbles:true}));
          document.querySelector('[data-shop-product="wood"]')?.click();
          result.selectedWood=document.querySelector('#shop-entry-id')?.textContent;
        }
      }
      if(bar)result.issues[key]=bar.slice(0,100);
    }
    result.ok=Boolean(owner)&&!window.__CTW_ERRORS?.length&&Object.keys(result.pages).length===25;
    if(result.ok&&Object.keys(result.issues).length){
      result.ok=false;result.error='Check IPC and page issues';
    }
    if(!result.ok&&!result.error)result.error=String(window.__CTW_ERRORS?.[0]||'no loaded world').slice(0,120);
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240)})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result)}),{once:true});
})();
