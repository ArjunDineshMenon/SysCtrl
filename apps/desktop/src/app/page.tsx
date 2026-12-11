import rootPackage from '../../../../package.json';
import DesktopEntry from '../components/DesktopEntry';

export default function DesktopPage() {
  return <DesktopEntry version={rootPackage.version} />;
}
