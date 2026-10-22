"""Inspect/control only a recorded workspace QEMU lab process via local QMP."""
import argparse, json, pathlib, socket, time


def text_keys(value):
    """Encode literal ASCII before sending anything; Enter is always separate."""
    if not value or len(value) > 512 or not value.isascii() or any(c in value for c in '\r\n\t'):
        raise ValueError('Use one nonempty ASCII line up to 512 characters; Enter is a separate action')
    normal = dict(zip('0123456789abcdefghijklmnopqrstuvwxyz', '0123456789abcdefghijklmnopqrstuvwxyz'))
    normal.update({' ': 'spc', '-': 'minus', '=': 'equal', '[': 'bracket_left', ']': 'bracket_right', ';': 'semicolon', "'": 'apostrophe', '\\': 'backslash', ',': 'comma', '.': 'dot', '/': 'slash', '`': 'grave_accent'})
    shifted = dict(zip('!@#$%^&*()_+{}:"|<>?~', '1234567890-=[];\'\\,./`'))
    result = []
    for character in value:
        if character in normal:
            result.append([normal[character]])
        elif character.isupper():
            result.append(['shift', normal[character.lower()]])
        elif character in shifted:
            result.append(['shift', normal[shifted[character]]])
        else:
            raise ValueError('Unsupported keyboard character')
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('directory')
    parser.add_argument('command', choices=['status', 'screenshot', 'diagnostics', 'powerdown', 'quit', 'key', 'text'])
    chords = {'ret': ['ret'], 'esc': ['esc'], 'spc': ['spc'], 'tab': ['tab'], 'win-r': ['meta_l', 'r'], 'alt-f4': ['alt', 'f4'], 'setup-shell': ['shift', 'f10'], 'break-script': ['ctrl', 'c']}
    parser.add_argument('--key', choices=chords)
    parser.add_argument('--text')
    args = parser.parse_args()
    encoded = text_keys(args.text) if args.command == 'text' and args.text is not None else None
    if args.command == 'text' and encoded is None:
        parser.error('--text is required')
    if args.command == 'key' and not args.key:
        parser.error('--key is required')
    workspace = pathlib.Path(__file__).resolve().parent.parent
    directory = pathlib.Path(args.directory).resolve()
    if not directory.is_relative_to(workspace / '.tools'):
        raise SystemExit('Lab evidence must remain in workspace .tools')
    record = json.loads((directory / 'vm.json').read_text(encoding='utf-8-sig'))
    if not record.get('VmName'):
        raise SystemExit('A recorded VM identity is mandatory')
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
        if request('query-name').get('name') != record['VmName']:
            raise SystemExit('QMP endpoint does not match this recorded lab VM')
        if args.command == 'diagnostics':
            result = {
                'status': request('query-status'),
                'cpus': request('query-cpus-fast'),
                'blocks': request('query-block'),
                'registers': request('human-monitor-command', {'command-line': 'info registers'}),
            }
            (directory / 'diagnostics.json').write_text(json.dumps(result, indent=2), encoding='utf-8')
            print(json.dumps(result, indent=2))
        elif args.command == 'screenshot':
            target = directory / 'screen.ppm'
            request('screendump', {'filename': str(target)})
            from PIL import Image
            Image.open(target).save(directory / 'screen.png')
            print(directory / 'screen.png')
        elif args.command == 'key':
            print(request('send-key', {'keys': [{'type': 'qcode', 'data': key} for key in chords[args.key]]}))
        elif args.command == 'text':
            for keys in encoded:
                request('send-key', {'keys': [{'type': 'qcode', 'data': key} for key in keys], 'hold-time': 40})
                time.sleep(0.08)
            print(json.dumps({'typed_characters': len(encoded), 'enter_sent': False}))
        else:
            print(request({'status': 'query-status', 'powerdown': 'system_powerdown', 'quit': 'quit'}[args.command]))

if __name__ == '__main__':
    main()
