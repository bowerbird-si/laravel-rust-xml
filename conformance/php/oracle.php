<?php
declare(strict_types=1);

use Sabre\Xml\{Service, Reader, Element, Deserializer};

function dispatch(array $case): mixed
{
    $service = new Service();
    $service->namespaceMap = $case['map'] ?? [];
    try {
        if (isset($case['root'])) {
            $value = $case['value'] ?? null;
            if (isset($case['kind'])) {
                $value = match ($case['kind']) {
                    'cdata' => new Element\Cdata($value),
                    'uri' => new Element\Uri($value),
                    'enum' => new Element\Elements($value),
                    'fragment' => new Element\XmlFragment($value),
                };
            }
            return $service->write($case['root'], $value, $case['context'] ?? null);
        }
        $r = $service->getReader();
        $r->elementMap['r'] = match ($case['kind'] ?? '') {
            'mixed' => Deserializer\mixedContent(...),
            'enum' => Deserializer\enum(...),
            'keys' => Deserializer\keyValue(...),
            'repeat' => fn(Reader $r) => Deserializer\repeatingElements($r, 'a'),
            'text' => fn(Reader $r) => $r->readText(),
            default => Element\Base::class,
        };
        $r->XML(isset($case['bytes']) ? base64_decode($case['bytes']) : $case['xml']);
        return $r->parse();
    } catch (Throwable $e) {
        return ['error' => true];
    }
}
