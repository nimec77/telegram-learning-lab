const {readFileSync}=require('node:fs');
const {JSDOM}=require('jsdom');
const assert=require('node:assert/strict');
const {readdirSync}=require('node:fs');
const pages=readdirSync('interview').filter(name=>/^day-\d+\.html$/.test(name));
assert.ok(pages.length,'no interview lessons found');
for(const page of pages){
  const dom=new JSDOM(readFileSync('interview/'+page,'utf8'),{runScripts:'dangerously'});
  const d=dom.window.document, form=d.querySelector('#quiz-form'), feedback=d.querySelector('#quiz-feedback');
  assert.ok(form && feedback,page+' is missing its quiz');
  const options=[...form.querySelectorAll('input[type=radio]')];
  assert.deepEqual(options.map(input=>input.value),['A','B','C','D']);
  assert.equal(new Set(options.map(input=>input.name)).size,1);
  assert.equal(form.checkValidity(),false);
  assert.equal(feedback.textContent.trim(),'');
  const submit=()=>form.dispatchEvent(new dom.window.Event('submit',{bubbles:true,cancelable:true}));
  submit(); assert.match(feedback.textContent,/^Choose/);
  const results=options.map(input=>{
    input.click(); assert.equal(feedback.textContent,'');
    assert.equal(form.checkValidity(),true);
    submit();
    return feedback.textContent;
  });
  assert.equal(results.filter(s=>s.startsWith('Correct.')).length,1);
  assert.equal(results.filter(s=>s.startsWith('Not quite.')).length,3);
  if(page==='day-01.html') assert.match(results[2],/^Correct\..*already in the context/);
  assert.equal(new Set(results).size,4);
  dom.window.close();
  console.log('PASS: '+page+' quiz checks selection and gives unique feedback for each choice');
}
