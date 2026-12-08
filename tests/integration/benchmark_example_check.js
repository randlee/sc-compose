// Execute each bundled page's chart-binding script against its own ECharts build.
const fs = require('fs');
const Module = require('module');
const vm = require('vm');

const pagePath = process.argv[2];
if (!pagePath) throw new Error('usage: node benchmark_example_check.js page.html');
const html = fs.readFileSync(pagePath, 'utf8');
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(match => match[1]);
if (scripts.length !== 2) throw new Error(`expected vendor and binding scripts, found ${scripts.length}`);

const vendorModule = new Module(`${pagePath}.echarts.js`, module);
vendorModule.filename = `${pagePath}.echarts.js`;
vendorModule.paths = Module._nodeModulePaths(process.cwd());
vendorModule._compile(scripts[0], vendorModule.filename);
const bundledEcharts = vendorModule.exports;
if (bundledEcharts.version !== '5.6.0') {
  throw new Error(`expected bundled ECharts 5.6.0, found ${bundledEcharts.version}`);
}

const dataMatch = html.match(/<script id="chart-data" type="application\/json">([\s\S]*?)<\/script>/);
if (!dataMatch) throw new Error('chart-data JSON block is missing');
const data = JSON.parse(dataMatch[1]);
const elements = data.charts.map((_, index) => ({dataset: {chart: String(index)}}));
let drawn = 0;
const echarts = {
  init: () => {
    const chart = bundledEcharts.init(null, null, {
      renderer: 'svg', ssr: true, width: 640, height: 320,
    });
    return {
      setOption: option => {
        chart.setOption(option);
        const svg = chart.renderToSVGString();
        if (!svg.includes('<path')) throw new Error('chart rendered no SVG paths');
        drawn += 1;
        chart.dispose();
      },
    };
  },
};
vm.runInNewContext(scripts[1], {
  document: {
    getElementById: () => ({textContent: dataMatch[1]}),
    querySelectorAll: () => elements,
  },
  echarts,
  window: {addEventListener() {}},
});
if (drawn !== data.charts.length) {
  throw new Error(`drawn ${drawn} of ${data.charts.length} chart(s)`);
}
console.log(`${pagePath}: rendered ${drawn} chart(s) with ECharts ${bundledEcharts.version}`);
