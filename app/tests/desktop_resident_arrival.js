(() => {
  if(window!==window.top)return;
  const expected=/*CHECKED_TRIAL*/null;
  const result={ok:false,clicks:0};
  const find=s=>document.querySelector(s);
  const check=(v,msg)=>{ if(!v) throw Error(msg); };
  async function wait(test,label){
    const end=performance.now()+26000;
    while(!test()){
      if(performance.now()>end) throw Error(label+' '+(find('[data-dwarf-spawn-result]')?.textContent || ''));
      await new Promise(resolve=>setTimeout(resolve,50));
    }
  }
  async function run(){
    await wait(()=>window.navigate&&window.CTWLive,'加载工具');
    window.navigate('creatures','pets');
    await window.CTWLive.refresh();
    await wait(()=>find('[data-pet-panel]')&&find('[data-go="creatures"][data-view=""]'),'打开宠物页');
    find('[data-go="creatures"][data-view=""]').click();
    await wait(()=>window.designState.v2View===''&&find('[data-action="spawn-dwarf"]:enabled'),'回到居民列表');
    await window.CTWLive.refresh();
    find('[data-action="spawn-dwarf"]').click();
    await wait(()=>find('.dwarf-spawn-dialog')?.spawnOptions,'打开生成窗口');
    const options=find('.dwarf-spawn-dialog').spawnOptions;
    check(options.pid===expected.pid && options.world_session===expected.world &&
      !options.ready_note && options.resident_count===expected.count,'世界或名单已变化');
    const gender=find('#dwarf-spawn-gender');
    gender.value=expected.gender;
    gender.dispatchEvent(new Event('change',{bubbles:true}));
    const names=find('#dwarf-spawn-name');
    names.value=String(expected.index);
    check(names.selectedOptions[0]?.textContent===expected.name && !names.disabled,'姓名不一致');
    const submit=find('[data-live-dwarf-spawn-confirm]:enabled');
    check(submit && !result.clicks,'生成按钮状态异常');
    result.clicks++;
    submit.click();
    check(submit.disabled,'未锁住重复提交');
    await wait(()=>!find('.dwarf-spawn-dialog')||find('.dwarf-spawn-actions button')?.disabled===false,'等待主仓库到达');
    check(!find('.dwarf-spawn-dialog'),find('[data-dwarf-spawn-result]')?.textContent || '未确认到达');
    await wait(()=>find('#dwarf-body tr[aria-selected="true"] b')?.textContent===expected.name,'新居民未选中');
    result.name=expected.name;
    result.count=document.querySelectorAll('#dwarf-body tr[data-dwarf]').length;
    check(result.count===expected.count+1,'列表数量不符');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e.message||e);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
