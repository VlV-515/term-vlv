// Tests the real app: its window, zsh, and a server that only listens on this Mac. Everything
// lives in a temporary folder, so the data and the SSH keys of the person are never used.
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { connect, createServer } from 'node:net';
import { userInfo } from 'node:os';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const dir = realpathSync(mkdtempSync('/tmp/tv-app-'));
const at = (...parts) => join(dir, ...parts);
const processes = [];
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const start = (command, args, options = {}) => {
  const child = spawn(command, args, { cwd: root, stdio: 'ignore', ...options });
  processes.push(child);
  return child;
};
const answers = (port) =>
  new Promise((resolve) => {
    const socket = connect(port, '127.0.0.1', () => (socket.destroy(), resolve(true)));
    socket.on('error', () => resolve(false));
  });
const freePort = () =>
  new Promise((resolve) => {
    const server = createServer().listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
async function until(what, test, seconds) {
  for (let left = seconds * 10; left > 0; left--) {
    if (await test()) return;
    await pause(100);
  }
  throw new Error(`Waited too long for ${what}`);
}

let failed = 1;
try {
  execFileSync('cargo', ['build', '--quiet'], { cwd: join(root, 'src-tauri'), stdio: 'inherit' });
  if (!(await answers(1460))) start('npx', ['vite']);

  const passphrase = 'only for this test';
  const port = await freePort();
  for (const folder of ['home/.ssh', 'remote', 'mac', 'data']) mkdirSync(at(folder), { recursive: true });
  for (const [name, secret] of [['host', ''], ['key', passphrase]]) execFileSync('ssh-keygen', ['-q', '-t', 'ed25519', '-C', 'test', '-N', secret, '-f', at(name)]);
  copyFileSync(at('key.pub'), at('authorized'));
  writeFileSync(at('remote/hello.txt'), 'hello');
  writeFileSync(
    at('sshd_config'),
    `ListenAddress 127.0.0.1\nPort ${port}\nHostKey ${dir}/host\nPidFile none\nAuthorizedKeysFile ${dir}/authorized\nStrictModes no\nUsePAM no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nSubsystem sftp internal-sftp\n`,
  );
  const config = `Host box\n  HostName 127.0.0.1\n  Port ${port}\n  User ${userInfo().username}\n  IdentityFile ${dir}/key\n  IdentitiesOnly yes\n  IdentityAgent none\n  UserKnownHostsFile ${dir}/known\n  StrictHostKeyChecking accept-new\n`;
  writeFileSync(at('home/.ssh/config'), config);
  writeFileSync(at('home/.zshrc'), "PROMPT='%1~ $ '\n");
  start('/usr/sbin/sshd', ['-D', '-f', at('sshd_config'), '-E', at('sshd.log')]);
  await until('the web server', () => answers(1460), 20);
  await until('sshd', () => answers(port), 5);

  failed = 0;
  for (const phase of [1, 2]) {
    const values = { CONFIG: at('home/.ssh/config'), PASSPHRASE: passphrase, MAC: at('mac'), REMOTE: at('remote'), PHASE: phase };
    const constants = Object.entries(values).map(([name, value]) => `const ${name} = ${JSON.stringify(value)};`);
    writeFileSync(at('script.js'), `{${constants.join('\n')}\n${readFileSync(join(root, 'tests/app.js'), 'utf8')}}`);
    const env = { ...process.env, HOME: at('home'), ZDOTDIR: '', TERM_VLV_DATA_DIR: at('data'), TERM_VLV_SCRIPT: at('script.js') };
    delete env.ZDOTDIR;
    const app = start(join(root, 'src-tauri/target/debug/term-vlv'), [], { env, stdio: ['ignore', 'inherit', 'inherit'] });
    const ended = () => app.exitCode !== null || app.signalCode !== null;
    await until('the end', ended, 60).catch(() => console.log(`✗ part ${phase} did not end`) ?? failed++);
    const file = at('data/library.json');
    const { results, ...library } = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {};
    if (!results) throw new Error('The app closed without a result');
    for (const { name, ok, error } of results) {
      console.log(`${ok ? '✓' : '✗'} ${name}${ok ? '' : `\n    ${error}`}`);
      if (!ok) failed++;
    }
    writeFileSync(file, JSON.stringify(library));
  }
  const logins = readFileSync(at('sshd.log'), 'utf8').match(/Accepted publickey/g)?.length;
  console.log(`${logins === 1 ? '✓' : '✗'} one login for the terminal and the files (${logins})`);
  if (logins !== 1) failed++;
} finally {
  for (const child of processes) child.kill();
  rmSync(dir, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : 'All passed');
process.exit(failed ? 1 : 0);
