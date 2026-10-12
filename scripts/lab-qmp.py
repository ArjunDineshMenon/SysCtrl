"""Inspect/control only a recorded workspace QEMU lab process via local QMP."""
import argparse, json, pathlib, socket

parser = argparse.ArgumentParser()
parser.add_argument('directory')
parser.add_argument('command', choices=['status', 'screenshot', 'powerdown', 'quit', 'key'])
parser.add_argument('--key', choices=['ret', 'esc', 'spc'])
args = parser.parse_args()
workspace = pathlib.Path(__file__).resolve().parent.parent
directory = pathlib.Path(args.directory).resolve()
if not directory.is_relative_to(workspace / '.tools'):
    raise SystemExit('Lab evidence must remain in workspace .tools')
record = json.loads((directory / 'vm.json').read_text(encoding='utf-8-sig'))
with socket.create_connection(('127.0.0.1', record['QmpPort']), timeout=10) as connection:
    stream = connection.makefile('rwb')
    json.loads(stream.readline())
    def request(command, arguments=None):
        stream.write((json.dumps({'execute': command, 'arguments': arguments or {}})+'\n').encode())
        stream.flush()
        while True:
            response = json.loads(stream.readline())
            if 'event' not in response:
                if 'error' in response:
                    raise RuntimeError(response['error'])
                return response['return']
    request('qmp_capabilities')
    if record.get('VmName') and request('query-name').get('name') != record['VmName']:
        raise SystemExit('QMP endpoint does not match this recorded lab VM')
    if args.command == 'screenshot':
        target = directory / 'screen.ppm'
        request('screendump', {'filename': str(target)})
        from PIL import Image
        Image.open(target).save(directory / 'screen.png')
        print(directory / 'screen.png')
    elif args.command == 'key':
        if not args.key:
            raise SystemExit('--key is required')
        print(request('send-key', {'keys': [{'type': 'qcode', 'data': args.key}]}))
    else:
        print(request({'status': 'query-status', 'powerdown': 'system_powerdown', 'quit': 'quit'}[args.command]))
